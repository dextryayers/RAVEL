//! RAVEL `app-services` — the facade every adapter talks to (Tauri commands
//! PHASE-01, MCP server PHASE-08, AI tools PHASE-09, scripting PHASE-12).
//!
//! Responsibilities: DTOs, request validation, `RavelError → ApiError` wire
//! mapping, and audit logging of mutating actions. No Tauri types here — the
//! desktop shell is a thin translation layer over these methods.

use app_core::{AppCore, Config, DisassemblyMode, RawParams};
use event_system::EventBus;
use serde::{Deserialize, Serialize};
use app_domain::AnnotationRecord;
use shared_types::{ApiError, Confidence, ImageId, RavelError};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use telemetry::AuditEvent;

/// Wire/IPC contract version (bump on DTO breaking changes).
pub const API_VERSION: u32 = 1;

/// Response to the `ping` command (liveness + versions, no project needed).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PingResponse {
    /// Contract version.
    pub api_version: u32,
    /// Application version.
    pub app_version: String,
    /// Project schema version, when a project is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<u32>,
    /// Whether a project currently open in this session.
    pub project_open: bool,
}

/// Serializable IR block response for data-service consumers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IrBlockDto {
    /// Dense block id.
    pub id: u32,
    /// Start RVA.
    pub start_rva: String,
    /// IR operations as schema-versioned JSON.
    pub ops: Vec<serde_json::Value>,
    /// Successor block ids.
    pub successors: Vec<u32>,
    /// Predecessor block ids.
    pub predecessors: Vec<u32>,
}

/// Serializable IR function response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IrFunctionDto {
    /// IR schema version.
    pub schema_version: u32,
    /// Function id.
    pub function_id: String,
    /// Entry address.
    pub entry_rva: String,
    /// Blocks.
    pub blocks: Vec<IrBlockDto>,
    /// Parameters as JSON varnodes.
    pub params: Vec<serde_json::Value>,
    /// Returns as JSON varnodes.
    pub returns: Vec<serde_json::Value>,
    /// Coverage ratio.
    pub lifted_fraction: f64,
    /// Diagnostics.
    pub diagnostics: Vec<String>,
}

/// Serializable CFG analysis response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlFlowDto {
    /// Function id.
    pub function_id: String,
    /// Dominator map (`block` → sorted dominators).
    pub dominators: std::collections::BTreeMap<u32, Vec<u32>>,
    /// Natural loops as block-id lists.
    pub loops: Vec<Vec<u32>>,
}

/// Serializable pseudocode response with backend provenance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PseudocodeDto {
    /// Function entry RVA.
    pub entry_rva: String,
    /// Pseudocode text.
    pub text: String,
    /// Backend provenance metadata.
    pub provenance: serde_json::Value,
    /// Source map.
    pub source_map: Vec<decompiler_core::SourceMapEntry>,
    /// Experimental native flag.
    pub experimental: bool,
    /// Variable hypotheses as JSON (experimental, may be empty).
    pub variables: Vec<serde_json::Value>,
    /// Type and signature hypotheses as JSON (experimental, may be empty).
    pub types: Vec<serde_json::Value>,
    /// Native decompiler diagnostics for this function.
    pub diagnostics: Vec<String>,
}

/// Analysis status event snapshot for UI task/state surfaces.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisStatusDto {
    /// Run id.
    pub run_id: String,
    /// Image id.
    pub image_id: String,
    /// Pass name.
    pub pass: String,
    /// Progress 0–100.
    pub percent: u8,
    /// Status (`queued`, `running`, `done`, `failed`).
    pub status: String,
    /// Human-readable message.
    pub message: String,
}

impl IrFunctionDto {
    /// Convert a native IR function to an IPC-safe DTO.
    pub fn from_ir(function: &intermediate_representation::IrFunction) -> Result<Self, RavelError> {
        let coverage = function.coverage();
        Ok(Self {
            schema_version: intermediate_representation::IR_SCHEMA_VERSION,
            function_id: function.id.to_string(),
            entry_rva: format!("{:#x}", function.entry.rva.as_u64()),
            blocks: function
                .blocks
                .iter()
                .map(|block| {
                    Ok(IrBlockDto {
                        id: block.id.0,
                        start_rva: format!("{:#x}", block.start_rva.as_u64()),
                        ops: block.instrs.iter().map(to_json).collect::<Result<_, _>>()?,
                        successors: block.succ.iter().map(|id| id.0).collect(),
                        predecessors: block.pred.iter().map(|id| id.0).collect(),
                    })
                })
                .collect::<Result<_, RavelError>>()?,
            params: function.params.iter().map(to_json).collect::<Result<_, _>>()?,
            returns: function.returns.iter().map(to_json).collect::<Result<_, _>>()?,
            lifted_fraction: coverage.lifted_fraction(),
            diagnostics: function.diagnostics.clone(),
        })
    }
}

fn to_json<T: Serialize>(value: &T) -> Result<serde_json::Value, RavelError> {
    serde_json::to_value(value).map_err(|e| RavelError::Internal { bug: e.to_string() })
}

impl ControlFlowDto {
    /// Convert CFG facts to an IPC-safe DTO.
    pub fn from_cfg(
        function_id: shared_types::FunctionId,
        cfg: &analysis_controlflow::ControlFlowGraph,
    ) -> Self {
        Self {
            function_id: function_id.to_string(),
            dominators: cfg
                .dominators
                .iter()
                .map(|(id, doms)| (id.0, doms.iter().map(|dom| dom.0).collect()))
                .collect(),
            loops: cfg.loops.iter().map(|l| l.body.iter().map(|id| id.0).collect()).collect(),
        }
    }
}

impl PseudocodeDto {
    /// Convert normalized pseudocode to an IPC-safe DTO.
    pub fn from_pseudocode(
        value: &decompiler_core::Pseudocode,
        diagnostics: &[String],
    ) -> Result<Self, RavelError> {
        Ok(Self {
            entry_rva: format!("{:#x}", value.function.rva.as_u64()),
            text: value.text.clone(),
            provenance: serde_json::to_value(&value.provenance)
                .map_err(|e| RavelError::Internal { bug: e.to_string() })?,
            source_map: value.source_map.clone(),
            experimental: value.experimental,
            variables: value.variables.clone(),
            types: value.types.clone(),
            diagnostics: diagnostics.to_vec(),
        })
    }
}

/// Serializable single-function language conversion (PLAN-2 P2-04).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConvertedCodeDto {
    /// Function entry RVA (`0x...`).
    pub entry_rva: String,
    /// Target language id (`c`, `cpp`, `rust`, `python`, `go`, `ruby`).
    pub language: String,
    /// Converted structural rendering (experimental).
    pub code: String,
    /// Always true in PLAN-2: conversion is a reading aid, not recompilation.
    pub experimental: bool,
    /// Type and signature hypothesis count from the source pseudocode.
    pub types_count: usize,
    /// Variable hypothesis count from the source pseudocode.
    pub variables_count: usize,
}

/// Serializable whole-program conversion summary (PLAN-2 P2-04).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConvertedProgramDto {
    /// Target language id.
    pub language: String,
    /// Concatenated converted functions in callees-first order.
    pub code: String,
    /// Entry RVAs actually included, in output order.
    pub functions: Vec<String>,
    /// Bodies omitted as byte-identical duplicates.
    pub deduplicated: usize,
    /// Candidates not converted because of the function cap.
    pub remaining: usize,
    /// Always true in PLAN-2.
    pub experimental: bool,
}

/// One stored cross-reference row (PLAN-2 P2-02).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XrefDto {
    /// Source instruction RVA as hex.
    pub from_rva: String,
    /// Target RVA as hex, or `null` for unresolved indirect sites.
    pub to_rva: Option<String>,
    /// Kind: `call`, `jump`, or `indirect-site`.
    pub kind: String,
    /// Producer confidence label.
    pub confidence: String,
    /// Producer rationale.
    pub rationale: String,
}

/// Bounded xref list for one target RVA.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XrefListDto {
    /// Target RVA as hex.
    pub target_rva: String,
    /// Sources pointing at the target (bounded page).
    pub xrefs: Vec<XrefDto>,
    /// Total matching rows before the page cap.
    pub total: usize,
    /// True when the page cap hid rows.
    pub truncated: bool,
}

/// One analyst annotation row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotationDto {
    /// Attachment RVA as hex.
    pub rva: String,
    /// Kind: `comment`, `note`, or `bookmark`.
    pub kind: String,
    /// Body text.
    pub body: String,
    /// Actor who wrote it.
    pub actor: String,
    /// Creation time (unix ms).
    pub created_at_ms: i64,
}

/// One call-graph node: a stored function candidate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallGraphNodeDto {
    /// Function entry RVA as hex.
    pub entry_rva: String,
    /// Analyst or symbol name, when known.
    pub name: Option<String>,
    /// BFS level from the image entry, or `null` when unreachable.
    pub level: Option<u32>,
}

/// One call-graph edge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallGraphEdgeDto {
    /// Caller entry RVA as hex.
    pub from_rva: String,
    /// Callee entry RVA as hex.
    pub to_rva: String,
    /// Edge kind from the xref row (`call` or `jump`).
    pub kind: String,
}

/// Call graph summary for one image (PLAN-2 P2-02).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallGraphDto {
    /// Function nodes in entry order (bounded).
    pub nodes: Vec<CallGraphNodeDto>,
    /// Direct edges between node entries (bounded).
    pub edges: Vec<CallGraphEdgeDto>,
    /// Unresolved indirect branch sites counted during disassembly.
    pub unresolved_indirect_count: usize,
    /// True when node or edge caps hid rows.
    pub truncated: bool,
}

/// Request to create a project in a directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateProjectRequest {
    /// Target directory (created if missing; must not already hold a project).
    pub dir: String,
    /// Project display name.
    pub name: String,
}

/// Request to open an existing project directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenProjectRequest {
    /// Directory containing `project.sqlite`.
    pub dir: String,
}

/// Project DTO returned to UI/MCP callers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectDto {
    /// Project id (UUID string).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Creation time (unix ms).
    pub created_at_ms: i64,
    /// Schema version after migration.
    pub schema_version: u32,
    /// Integrity check result at open time.
    pub integrity_ok: bool,
    /// Project directory path (analyst-chosen; display only).
    pub dir: String,
}

/// Request to import a binary file into the open project (PHASE-02).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportBinaryRequest {
    /// Analyst-chosen file path (display identity; SHA-256 is the identity).
    pub path: String,
    /// Raw-firmware load base as hex (`0x08000000`) or decimal. Present
    /// (with or without `raw_arch`) selects the raw loader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_base: Option<String>,
    /// Analyst-selected arch for raw loads (`arm`, `riscv32`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_arch: Option<String>,
}

/// One imported image (import-command response row).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedImageDto {
    /// Image id (UUID string).
    pub id: String,
    /// SHA-256 hex of the source bytes.
    pub sha256: String,
    /// Source path as imported.
    pub source_path: String,
    /// Source size in bytes.
    pub size_bytes: u64,
    /// Normalised format id.
    pub format: String,
    /// Normalised arch id, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
    /// Entry RVA as hex (`0x…`), when the format provides one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_rva: Option<String>,
    /// Sections persisted.
    pub sections_count: usize,
    /// Symbols persisted.
    pub symbols_count: usize,
    /// Strings extracted + persisted.
    pub strings_count: usize,
    /// Relocations counted at parse time.
    pub relocation_count: u64,
    /// Honest parser notes.
    pub notes: Vec<String>,
}

/// Compact image row for project image lists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageSummaryDto {
    /// Image id (UUID string).
    pub id: String,
    /// SHA-256 hex.
    pub sha256: String,
    /// Source path as imported.
    pub source_path: String,
    /// Source size in bytes.
    pub size_bytes: u64,
    /// Normalised format id.
    pub format: String,
    /// Normalised arch id, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
    /// Entry RVA hex, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_rva: Option<String>,
    /// Preferred base as hex (VA derivation only).
    pub preferred_base: String,
    /// Stored section count.
    pub sections_count: u64,
    /// Stored symbol count.
    pub symbols_count: u64,
    /// Stored string count.
    pub strings_count: u64,
}

/// Section/segment row for the metadata inspector.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionDto {
    /// Section name.
    pub name: String,
    /// RVA as hex.
    pub rva: String,
    /// Virtual size.
    pub vsize: u64,
    /// File offset.
    pub file_off: u64,
    /// File-backed size.
    pub file_size: u64,
    /// Permission bits (1=r, 2=w, 4=x).
    pub perms: u8,
    /// Classification (`text`, `data`, `rodata`, `bss`, …).
    pub kind: String,
    /// Executable flag (perms & 4).
    pub executable: bool,
}

/// Region classification over the section map (PLAN-2 P2-01).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionDto {
    /// Region start RVA as hex.
    pub start_rva: String,
    /// Region end RVA (exclusive) as hex.
    pub end_rva: String,
    /// Classification: `code`, `data`, or `unknown`.
    pub kind: String,
    /// Classification source: `section` or `entry` carve-out.
    pub source: String,
}

/// Symbol row for the metadata inspector.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolDto {
    /// Raw name.
    pub name: String,
    /// Demangled name, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demangled: Option<String>,
    /// Defined RVA as hex; absent for imports/undefined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rva: Option<String>,
    /// Kind (`function`, `object`, …).
    pub kind: String,
    /// Binding (`global`, `local`, `import`, `export`, `debug`, …).
    pub binding: String,
    /// Confidence label (snake_case, App. B.3).
    pub confidence: String,
    /// Producer rationale.
    pub rationale: String,
}

/// Extracted string row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StringDto {
    /// RVA as hex.
    pub rva: String,
    /// Byte length.
    pub len: u64,
    /// Encoding (`ascii` / `utf-16le`).
    pub encoding: String,
    /// Decoded text.
    pub text: String,
    /// Shannon entropy (bits/byte).
    pub entropy: f32,
}

/// Bounded image detail: complete sections, first pages of
/// symbols/strings, exact totals, mandatory truncation honesty flags.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageDetailDto {
    /// Image summary row.
    pub image: ImageSummaryDto,
    /// All sections.
    pub sections: Vec<SectionDto>,
    /// First page of symbols.
    pub symbols: Vec<SymbolDto>,
    /// Total stored symbols.
    pub symbols_total: u64,
    /// True when `symbols` is a page, not the whole set.
    pub symbols_truncated: bool,
    /// First page of strings.
    pub strings: Vec<StringDto>,
    /// Total stored strings.
    pub strings_total: u64,
    /// True when `strings` is a page, not the whole set.
    pub strings_truncated: bool,
    /// Region classification over the section map (PLAN-2 P2-01).
    pub regions: Vec<RegionDto>,
}

/// Maximum bytes returned by one hex-window request.
pub const MAX_HEX_WINDOW_BYTES: u32 = 4096;

/// Request one bounded byte window by RVA (hex viewer, PHASE-11).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageBytesWindowRequest {
    /// Image UUID string.
    pub image_id: String,
    /// Window start RVA as hex (`0x…`) or decimal.
    pub rva: String,
    /// Requested byte count (1..=4096).
    pub length: u32,
}

/// Bounded byte window with file offset + truncation honesty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageBytesWindowDto {
    /// Image UUID string (echo).
    pub image_id: String,
    /// Normalised window start RVA (`0x…`).
    pub rva: String,
    /// File offset backing `bytes[0]`.
    pub offset: u64,
    /// Window bytes (clamped at the section/file end).
    pub bytes: Vec<u8>,
    /// Total source file size in bytes.
    pub total_bytes: u64,
    /// True when fewer than the requested bytes were available.
    pub truncated: bool,
}

/// Instructions/blocks returned per disassembly response (App. J.2 caps;
/// totals + truncated flags stay honest beyond the page).
pub const MAX_DISASM_INSTRUCTIONS: usize = 1000;
/// Blocks returned per disassembly response.
pub const MAX_DISASM_BLOCKS: usize = 1000;

/// Request to disassemble one image (PHASE-03).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisassembleRequest {
    /// Image UUID string.
    pub image_id: String,
    /// Strategy: `recursive` (primary) or `linear`.
    pub mode: String,
    /// Decode ARM32 code as Thumb (explicit caller mode, RISK-07).
    #[serde(default)]
    pub thumb: bool,
}

/// One normalised instruction row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionDto {
    /// RVA as hex.
    pub rva: String,
    /// Encoded size in bytes.
    pub size: u32,
    /// Lowercase mnemonic.
    pub mnemonic: String,
    /// Operand manifestation texts.
    pub operands: Vec<String>,
    /// Flow label (`fallthrough`, `jump-cond`, `call`, …).
    pub flow: String,
    /// Direct target RVA hex, when statically known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch_target: Option<String>,
    /// Decode confidence label.
    pub confidence: String,
    /// Producer rationale.
    pub rationale: String,
}

/// One basic-block row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockDto {
    /// Start RVA hex.
    pub start_rva: String,
    /// End RVA hex (exclusive).
    pub end_rva: String,
    /// Successor block-start RVA hex list.
    pub successors: Vec<String>,
}

/// One scored function candidate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FunctionCandidateDto {
    /// Entry RVA hex.
    pub entry_rva: String,
    /// End RVA hex, when computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_rva: Option<String>,
    /// Symbol/analyst name, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Confidence tier label.
    pub confidence: String,
    /// App. E.1 signal breakdown.
    pub rationale: String,
}

/// Disassembly response with explicit truncation honesty.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DisassemblyDto {
    /// Image UUID string.
    pub image_id: String,
    /// Producing run UUID string.
    pub run_id: String,
    /// Strategy echo (`linear` / `recursive`).
    pub mode: String,
    /// Total instructions decoded by the run.
    pub instruction_total: usize,
    /// True when `instructions` is a capped page of the total.
    pub instructions_truncated: bool,
    /// First page of instructions.
    pub instructions: Vec<InstructionDto>,
    /// Total blocks built.
    pub block_total: usize,
    /// True when `blocks` is a capped page.
    pub blocks_truncated: bool,
    /// First page of blocks.
    pub blocks: Vec<BlockDto>,
    /// Scored candidates (persisted under `run_id`).
    pub candidates: Vec<FunctionCandidateDto>,
    /// Indirect sites with unknown targets (count).
    pub unresolved_indirect_count: usize,
    /// True when traversal hit the instruction cap.
    pub truncated: bool,
}

/// Request to persist the workspace layout JSON (Dockview serialisation in
/// PHASE-06; the PHASE-01 shell stores theme/density/panel state here).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetWorkspaceLayoutRequest {
    /// Layout JSON text. Must be a JSON object, bounded by
    /// `Config.limits.max_ipc_payload_bytes` (PLAN App. J.2).
    pub layout_json: String,
}

/// One release gate in the current evidence snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseGateDto {
    /// Stable gate identifier.
    pub id: String,
    /// Whether the gate blocks promotion.
    pub mandatory: bool,
    /// Gate state (`passed`, `failed`, `waived`, `unavailable`).
    pub status: String,
    /// Bounded evidence locators.
    pub evidence: Vec<String>,
    /// Whether an explicit waiver is attached.
    pub waiver_present: bool,
}

/// Release evidence snapshot exposed to UI/MCP callers.
///
/// The service has no signed artifact repository connected in this build, so a
/// snapshot with no verified records must remain unavailable instead of being
/// presented as a passing release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseStatusDto {
    /// Wire contract version.
    pub api_version: u32,
    /// Application version.
    pub app_version: String,
    /// Assigned release channel (`unassigned` until a runner supplies one).
    pub channel: String,
    /// Promotion state (`unavailable`, `failed`, `passed`, or `waived`).
    pub promotion_status: String,
    /// Verified artifact records currently attached to the snapshot.
    pub artifact_count: usize,
    /// Mandatory and informational gate states.
    pub gates: Vec<ReleaseGateDto>,
    /// Scope disclosure for the UI.
    pub disclosure: String,
}

/// First-run capability snapshot based on this service instance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingStatusDto {
    /// Whether this service instance answered the probe.
    pub backend_state: String,
    /// Application version.
    pub app_version: String,
    /// Wire contract version.
    pub api_version: u32,
    /// Open project schema version, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<u32>,
    /// Whether a project is open.
    pub project_open: bool,
    /// Open project display name, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_name: Option<String>,
    /// AI provider setup state (`not_assessed` when no probe ran).
    pub ai_provider_state: String,
    /// Sample project availability.
    pub sample_project_state: String,
    /// Concrete next analyst action.
    pub next_step: String,
}

/// Provenance attached to one evidence entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceProvenanceDto {
    /// Producing component or workflow.
    pub source: String,
    /// Address or evidence locator.
    pub locator: String,
}

/// One analyst evidence entry supplied for a case preview.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceEntryDto {
    /// Stable entry identifier.
    pub id: String,
    /// Bounded claim text.
    pub claim: String,
    /// Confidence label (`high`, `medium`, `low`, or `unknown`).
    pub confidence: String,
    /// Required provenance.
    pub provenance: EvidenceProvenanceDto,
}

/// Request an in-memory, non-persisted case-bundle preview.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseBundlePreviewRequest {
    /// Case identifier.
    pub case_id: String,
    /// Notebook revision being previewed.
    pub notebook_revision: u64,
    /// Evidence entries to validate and order.
    pub entries: Vec<EvidenceEntryDto>,
    /// Exact values to redact before preview/export.
    #[serde(default)]
    pub redaction_tokens: Vec<String>,
}

/// Deterministic case-bundle preview result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseBundlePreviewDto {
    /// Case identifier.
    pub case_id: String,
    /// Case-bundle schema revision.
    pub schema_revision: u32,
    /// Notebook revision.
    pub notebook_revision: u64,
    /// Validated, sorted, redacted entries.
    pub entries: Vec<EvidenceEntryDto>,
    /// Number of entries.
    pub entry_count: usize,
    /// Canonical integrity digest.
    pub integrity: String,
    /// Whether the preview satisfies export contracts.
    pub export_ready: bool,
    /// Always false for this preview operation.
    pub persisted: bool,
    /// User-visible scope disclosure.
    pub disclosure: String,
}

/// Service facade holding the optional open core. Not `Sync` by itself —
/// adapters serialise access (Tauri `Mutex<AppServices>`).
pub struct AppServices {
    core: Option<AppCore>,
    config: Config,
    jobs: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, JobRecord>>>,
}

#[derive(Clone)]
struct JobRecord {
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    inner: std::sync::Arc<std::sync::Mutex<JobInner>>,
}

struct JobInner {
    status: String,
    percent: u8,
    message: String,
    image_id: String,
    mode: String,
    result: Option<DisassemblyDto>,
    error: Option<String>,
}

/// Streaming disassembly job snapshot (PLAN-2 P2-06).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobDto {
    /// Job id returned by `create_disassembly_job`.
    pub job_id: String,
    /// `queued`, `running`, `done`, `cancelled`, or `failed`.
    pub status: String,
    /// Coarse progress percent (phase based, not a completion guarantee).
    pub percent: u8,
    /// Human-readable current phase message.
    pub message: String,
    /// Image being disassembled.
    pub image_id: String,
    /// Analysis mode label (`recursive` or `linear`).
    pub mode: String,
}

impl Default for AppServices {
    fn default() -> Self {
        Self::new()
    }
}

impl AppServices {
    /// Empty services (no project open) with default configuration.
    pub fn new() -> Self {
        Self {
            core: None,
            config: Config::default(),
            jobs: std::sync::Arc::new(std::sync::Mutex::new(
                std::collections::HashMap::new(),
            )),
        }
    }

    /// Empty services with an explicit configuration (validated when a
    /// project is created/opened, via `app-core`).
    pub fn with_config(config: Config) -> Self {
        Self {
            core: None,
            config,
            jobs: std::sync::Arc::new(std::sync::Mutex::new(
                std::collections::HashMap::new(),
            )),
        }
    }

    /// Active configuration (limits + scheduler caps).
    pub fn config(&self) -> Config {
        self.config
    }

    /// Liveness/version probe used by the shell on startup.
    pub fn ping(&self) -> PingResponse {
        let (schema_version, project_open) = match &self.core {
            Some(core) => (core.info().ok().map(|i| i.schema_version), true),
            None => (None, false),
        };
        PingResponse {
            api_version: API_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            schema_version,
            project_open,
        }
    }

    /// Create a project and make it current. Audited (tier 2, project-modify).
    pub fn create_project(&mut self, req: CreateProjectRequest) -> Result<ProjectDto, ApiError> {
        let dir = req.dir.trim();
        let name = req.name.trim();
        if dir.is_empty() {
            return Err(bad_request("dir must be non-empty"));
        }
        if name.is_empty() {
            return Err(bad_request("name must be non-empty"));
        }
        let core = AppCore::create_project(
            Path::new(dir),
            name,
            env!("CARGO_PKG_VERSION"),
            self.config,
            EventBus::default(),
        )
        .map_err(ApiError::from)?;
        let dto = dto_of(&core)?;
        let _ = core.record_audit(
            &AuditEvent::new("analyst", "project.create", "ok").with_tier(2),
        );
        self.core = Some(core);
        Ok(dto)
    }

    /// Open an existing project and make it current. Audited (tier 0 read-open
    /// of an analyst-chosen path still records an audit row).
    pub fn open_project(&mut self, req: OpenProjectRequest) -> Result<ProjectDto, ApiError> {
        let dir = req.dir.trim();
        if dir.is_empty() {
            return Err(bad_request("dir must be non-empty"));
        }
        let core = AppCore::open_project(Path::new(dir), self.config, EventBus::default())
            .map_err(ApiError::from)?;
        let dto = dto_of(&core)?;
        let _ = core.record_audit(
            &AuditEvent::new("analyst", "project.open", "ok").with_tier(0),
        );
        self.core = Some(core);
        Ok(dto)
    }

    /// Current project DTO, or `NOT_FOUND` when none is open.
    pub fn current_project(&self) -> Result<ProjectDto, ApiError> {
        match &self.core {
            Some(core) => dto_of(core),
            None => Err(no_project_error()),
        }
    }

    /// Close the current project (if any). Returns whether one was open.
    pub fn close_project(&mut self) -> bool {
        self.core.take().is_some()
    }

    /// Persist the workspace layout for the open project (tier 2,
    /// project-modify; audited). Rejects non-object JSON and payloads over
    /// the configured IPC cap with `LIMIT_EXCEEDED` — never silent truncation.
    pub fn set_workspace_layout(
        &mut self,
        req: SetWorkspaceLayoutRequest,
    ) -> Result<(), ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let cap = self.config.limits.max_ipc_payload_bytes;
        if req.layout_json.len() as u64 > cap {
            return Err(ApiError::from(RavelError::Limit {
                resource: "workspace_layout",
                limit: cap,
                observed: req.layout_json.len() as u64,
            }));
        }
        let parsed: serde_json::Value =
            serde_json::from_str(&req.layout_json).map_err(|e| {
                bad_request(&format!("layout_json must be valid JSON: {e}"))
            })?;
        if !parsed.is_object() {
            return Err(bad_request("layout_json must be a JSON object"));
        }
        core.store()
            .set_workspace_layout(&req.layout_json)
            .map_err(ApiError::from)?;
        let _ = core.record_audit(
            &AuditEvent::new("analyst", "workspace.layout.save", "ok").with_tier(2),
        );
        Ok(())
    }

    /// Stored workspace layout JSON for the open project, if any.
    pub fn workspace_layout(&self) -> Result<Option<String>, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        core.store().workspace_layout().map_err(ApiError::from)
    }

    /// Import a binary file into the open project (tier 2; audited in
    /// app-core). One summary per loaded image (archives expand).
    pub fn import_binary(
        &self,
        req: ImportBinaryRequest,
    ) -> Result<Vec<ImportedImageDto>, ApiError> {
        let path = req.path.trim();
        if path.is_empty() {
            return Err(bad_request("path must be non-empty"));
        }
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let raw = match (&req.raw_base, &req.raw_arch) {
            (None, None) => None,
            (base, arch) => {
                let base_value = match base {
                    Some(s) => parse_u64_flexible(s)?,
                    None => 0,
                };
                Some(RawParams {
                    base: base_value,
                    arch: arch.clone(),
                })
            }
        };
        let summaries = core
            .import_binary(Path::new(path), raw.as_ref())
            .map_err(ApiError::from)?;
        Ok(summaries
            .iter()
            .map(|s| ImportedImageDto {
                id: s.image.id.to_string(),
                sha256: s.image.sha256.clone(),
                source_path: s.image.source_path.clone(),
                size_bytes: s.image.size_bytes,
                format: s.image.format.clone(),
                arch: s.image.arch.clone(),
                entry_rva: s.image.entry_rva.map(|r| hex_addr(r.as_u64())),
                sections_count: s.sections,
                symbols_count: s.symbols,
                strings_count: s.strings,
                relocation_count: s.relocation_count,
                notes: s.notes.clone(),
            })
            .collect())
    }

    /// Image summaries for the open project.
    pub fn list_images(&self) -> Result<Vec<ImageSummaryDto>, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let images = core.list_images().map_err(ApiError::from)?;
        let mut out = Vec::with_capacity(images.len());
        for image in &images {
            let (sections, symbols, strings) =
                core.image_counts(image.id).map_err(ApiError::from)?;
            out.push(ImageSummaryDto {
                id: image.id.to_string(),
                sha256: image.sha256.clone(),
                source_path: image.source_path.clone(),
                size_bytes: image.size_bytes,
                format: image.format.clone(),
                arch: image.arch.clone(),
                entry_rva: image.entry_rva.map(|r| hex_addr(r.as_u64())),
                preferred_base: hex_addr(image.preferred_base),
                sections_count: sections,
                symbols_count: symbols,
                strings_count: strings,
            });
        }
        Ok(out)
    }

    /// Bounded detail for one image by UUID string id.
    pub fn image_detail(&self, image_id: &str) -> Result<ImageDetailDto, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let id = ImageId::from_str(image_id.trim())
            .map_err(|_| bad_request("image_id must be a UUID"))?;
        let detail = core.image_detail(id).map_err(ApiError::from)?;
        let (sections, symbols, strings) =
            core.image_counts(id).map_err(ApiError::from)?;
        let img = &detail.image;
        let section_dtos: Vec<SectionDto> = detail
            .sections
            .iter()
            .map(|s| SectionDto {
                name: s.name.clone(),
                rva: hex_addr(s.rva.as_u64()),
                vsize: s.vsize,
                file_off: s.file_off,
                file_size: s.file_size,
                perms: s.perms,
                kind: s.kind.clone(),
                executable: s.is_executable(),
            })
            .collect();
        let regions = build_regions(&section_dtos, img.entry_rva.map(|r| r.as_u64()));
        Ok(ImageDetailDto {
            image: ImageSummaryDto {
                id: img.id.to_string(),
                sha256: img.sha256.clone(),
                source_path: img.source_path.clone(),
                size_bytes: img.size_bytes,
                format: img.format.clone(),
                arch: img.arch.clone(),
                entry_rva: img.entry_rva.map(|r| hex_addr(r.as_u64())),
                preferred_base: hex_addr(img.preferred_base),
                sections_count: sections,
                symbols_count: symbols,
                strings_count: strings,
            },
            sections: section_dtos,
            regions,
            symbols_truncated: detail.symbols.len() as u64 > 0
                && (detail.symbols.len() as u64) < detail.symbols_total,
            symbols: detail
                .symbols
                .iter()
                .map(|s| SymbolDto {
                    name: s.name.clone(),
                    demangled: s.demangled.clone(),
                    rva: s.rva.map(|r| hex_addr(r.as_u64())),
                    kind: s.kind.clone(),
                    binding: s.binding.clone(),
                    confidence: confidence_label(s.meta.confidence).into(),
                    rationale: s.meta.rationale.clone(),
                })
                .collect(),
            symbols_total: detail.symbols_total,
            strings_truncated: detail.strings.len() as u64 > 0
                && (detail.strings.len() as u64) < detail.strings_total,
            strings: detail
                .strings
                .iter()
                .map(|s| StringDto {
                    rva: hex_addr(s.rva.as_u64()),
                    len: s.len,
                    encoding: s.encoding.clone(),
                    text: s.text.clone(),
                    entropy: s.entropy,
                })
                .collect(),
            strings_total: detail.strings_total,
        })
    }

    /// Bounded byte window by RVA for the hex viewer (tier 0 read).
    ///
    /// The RVA is translated through the image's section table; the window is
    /// clamped to file-backed bytes and reports `truncated` instead of
    /// inventing zero-fill contents.
    pub fn image_bytes_window(
        &self,
        req: &ImageBytesWindowRequest,
    ) -> Result<ImageBytesWindowDto, ApiError> {
        // Request-shape validation precedes state checks so malformed calls
        // fail identically with or without an open project.
        if req.length == 0 || req.length > MAX_HEX_WINDOW_BYTES {
            return Err(bad_request(&format!(
                "length must be 1..={MAX_HEX_WINDOW_BYTES}"
            )));
        }
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let id = ImageId::from_str(req.image_id.trim())
            .map_err(|_| bad_request("image_id must be a UUID"))?;
        let rva = parse_rva_value(&req.rva)?;
        let detail = self.image_detail(&id.to_string())?;
        // Section RVAs can be segment-relative (several sections share a
        // start), so prefer an exact start, then the greatest start at or
        // below the RVA with the smallest containing span.
        let mut best: Option<(&SectionDto, u64, u64)> = None;
        for section in &detail.sections {
            let Ok(start) = parse_rva_value(&section.rva) else {
                continue;
            };
            let span = section.vsize.max(section.file_size);
            if rva < start || rva >= start.saturating_add(span) {
                continue;
            }
            let replace = match &best {
                None => true,
                Some((_, best_start, best_span)) => {
                    start > *best_start || (start == *best_start && span < *best_span)
                }
            };
            if replace {
                best = Some((section, start, span));
            }
        }
        let section = best
            .map(|(section, _, _)| section)
            .ok_or_else(|| bad_request("rva is outside the image sections"))?;
        let start = parse_rva_value(&section.rva)?;
        let within = rva - start;
        if within >= section.file_size {
            return Err(bad_request(
                "rva is in the zero-fill tail beyond file-backed bytes",
            ));
        }
        let offset = section.file_off.saturating_add(within);
        let all = core.image_bytes(id).map_err(ApiError::from)?;
        let Some(slice) = usize::try_from(offset)
            .ok()
            .filter(|offset| *offset < all.len())
            .map(|offset| {
                let end = (offset + req.length as usize)
                    .min((section.file_off + section.file_size) as usize)
                    .min(all.len());
                (offset, end)
            })
        else {
            return Err(bad_request("rva is outside the source file"));
        };
        let (begin, end) = slice;
        Ok(ImageBytesWindowDto {
            image_id: id.to_string(),
            rva: hex_addr(rva),
            offset,
            truncated: (end - begin) < req.length as usize,
            bytes: all[begin..end].to_vec(),
            total_bytes: detail.image.size_bytes,
        })
    }

    /// Disassemble one image (tier 1; persists run + candidates in core).
    pub fn disassemble(&self, req: DisassembleRequest) -> Result<DisassemblyDto, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let id = ImageId::from_str(req.image_id.trim())
            .map_err(|_| bad_request("image_id must be a UUID"))?;
        let (mode, mode_label) = parse_disassembly_mode(&req.mode)?;
        let outcome = core
            .disassemble(id, mode, req.thumb)
            .map_err(ApiError::from)?;
        Ok(self.disassembly_dto(&req.image_id, mode_label, &outcome))
    }

    fn disassembly_dto(
        &self,
        image_id: &str,
        mode_label: &str,
        outcome: &app_core::DisassemblyOutcome,
    ) -> DisassemblyDto {
        let id = ImageId::from_str(image_id.trim()).unwrap_or_else(|_| ImageId::nil());
        // Recursive windows start at the image entry point, not at RVA 0:
        // header and section-alignment bytes decode as noise and must not
        // consume the bounded instruction window (PLAN-2 P2-01).
        let entry_rva = if mode_label == "recursive" {
            self.image_detail(image_id)
                .ok()
                .and_then(|detail| detail.image.entry_rva.as_deref().and_then(|v| parse_rva_value(v).ok()))
        } else {
            None
        };
        let start_index = match entry_rva {
            Some(entry) => outcome
                .instructions
                .iter()
                .position(|instruction| instruction.address.rva.as_u64() >= entry)
                .unwrap_or(0),
            None => 0,
        };
        let instructions: Vec<InstructionDto> = outcome
            .instructions
            .iter()
            .skip(start_index)
            .take(MAX_DISASM_INSTRUCTIONS)
            .map(|i| InstructionDto {
                rva: hex_addr(i.address.rva.as_u64()),
                size: i.size,
                mnemonic: i.mnemonic.clone(),
                operands: i.operands.iter().map(|o| o.text()).collect(),
                flow: i.flow_label().into(),
                branch_target: i.branch_target.map(|t| hex_addr(t.as_u64())),
                confidence: confidence_label(i.confidence).into(),
                rationale: i.rationale.clone(),
            })
            .collect();
        let blocks: Vec<BlockDto> = outcome
            .blocks
            .iter()
            .take(MAX_DISASM_BLOCKS)
            .map(|b| BlockDto {
                start_rva: hex_addr(b.start_rva.as_u64()),
                end_rva: hex_addr(b.end_rva.as_u64()),
                successors: b.successors.iter().map(|s| hex_addr(s.as_u64())).collect(),
            })
            .collect();
        DisassemblyDto {
            image_id: id.to_string(),
            run_id: outcome.run_id.to_string(),
            mode: mode_label.into(),
            instruction_total: outcome.instruction_total,
            instructions_truncated: outcome.instruction_total > instructions.len(),
            blocks_truncated: outcome.block_total > blocks.len(),
            block_total: outcome.block_total,
            instructions,
            blocks,
            candidates: outcome
                .candidates
                .iter()
                .map(|c| FunctionCandidateDto {
                    entry_rva: hex_addr(c.entry_rva.as_u64()),
                    end_rva: c.end_rva.map(|e| hex_addr(e.as_u64())),
                    name: c.name.clone(),
                    confidence: confidence_label(c.confidence).into(),
                    rationale: c.rationale.clone(),
                })
                .collect(),
            unresolved_indirect_count: outcome.unresolved_indirect.len(),
            truncated: outcome.truncated,
        }
    }

    /// Create a streaming disassembly job (PLAN-2 P2-06). Execution stays
    /// with the embedding host thread via `run_disassembly_job`.
    pub fn create_disassembly_job(
        &self,
        image_id: &str,
        mode: &str,
    ) -> Result<String, ApiError> {
        let _core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let id = ImageId::from_str(image_id.trim())
            .map_err(|_| bad_request("image_id must be a UUID"))?;
        let (_mode, mode_label) = parse_disassembly_mode(mode)?;
        let job_id = format!("job-{}", shared_types::RunId::new());
        let record = JobRecord {
            cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            inner: std::sync::Arc::new(std::sync::Mutex::new(JobInner {
                status: "queued".to_string(),
                percent: 0,
                message: "queued".to_string(),
                image_id: id.to_string(),
                mode: mode_label.to_string(),
                result: None,
                error: None,
            })),
        };
        self.jobs
            .lock()
            .map_err(|_| bad_request("job registry unavailable"))?
            .insert(job_id.clone(), record);
        Ok(job_id)
    }

    /// Execute a created disassembly job on the calling thread.
    /// Cancellation is cooperative: traversal stops at the next boundary
    /// and the partial outcome is kept with status `cancelled`.
    pub fn run_disassembly_job(&self, job_id: &str) {
        let record = match self.jobs.lock().ok().and_then(|jobs| jobs.get(job_id).cloned()) {
            Some(record) => record,
            None => return,
        };
        let set_state = |status: &str, percent: u8, message: &str| {
            if let Ok(mut inner) = record.inner.lock() {
                inner.status = status.to_string();
                inner.percent = percent;
                inner.message = message.to_string();
            }
        };
        set_state("running", 5, "starting");
        let (image_id, mode_label) = match record.inner.lock() {
            Ok(inner) => (inner.image_id.clone(), inner.mode.clone()),
            Err(_) => return,
        };
        let Some(core) = self.core.as_ref() else {
            set_state("failed", 0, "no project open");
            return;
        };
        let id = match ImageId::from_str(image_id.trim()) {
            Ok(id) => id,
            Err(_) => {
                set_state("failed", 0, "image_id must be a UUID");
                return;
            }
        };
        let mode = if mode_label == "linear" {
            DisassemblyMode::Linear
        } else {
            DisassemblyMode::Recursive
        };
        let cancel_flag = record.cancel.clone();
        let inner_progress = record.inner.clone();
        let progress = move |percent: u8, message: &str| {
            if let Ok(mut inner) = inner_progress.lock() {
                inner.percent = percent;
                inner.message = message.to_string();
            }
        };
        let cancelled = move || cancel_flag.load(std::sync::atomic::Ordering::SeqCst);
        match core.disassemble_with_control(id, mode, false, &cancelled, &progress) {
            Ok(outcome) => {
                let dto = self.disassembly_dto(&image_id, &mode_label, &outcome);
                let cancelled_now =
                    record.cancel.load(std::sync::atomic::Ordering::SeqCst);
                if let Ok(mut inner) = record.inner.lock() {
                    inner.result = Some(dto);
                    inner.percent = 100;
                    inner.status = if cancelled_now {
                        "cancelled".to_string()
                    } else {
                        "done".to_string()
                    };
                    inner.message = format!(
                        "{} instructions decoded",
                        outcome.instruction_total
                    );
                }
            }
            Err(error) => {
                if let Ok(mut inner) = record.inner.lock() {
                    inner.status = "failed".to_string();
                    inner.error = Some(format!("{error}"));
                    inner.message = "failed".to_string();
                }
            }
        }
    }

    fn job_record(&self, job_id: &str) -> Result<JobRecord, ApiError> {
        self.jobs
            .lock()
            .map_err(|_| bad_request("job registry unavailable"))?
            .get(job_id)
            .cloned()
            .ok_or_else(|| bad_request("unknown job_id"))
    }

    /// Snapshot of one disassembly job.
    pub fn disassembly_job_status(&self, job_id: &str) -> Result<JobDto, ApiError> {
        let record = self.job_record(job_id)?;
        let inner = record
            .inner
            .lock()
            .map_err(|_| bad_request("job state unavailable"))?;
        Ok(JobDto {
            job_id: job_id.to_string(),
            status: inner.status.clone(),
            percent: inner.percent,
            message: inner.message.clone(),
            image_id: inner.image_id.clone(),
            mode: inner.mode.clone(),
        })
    }

    /// Request cancellation of a queued or running job. Returns false
    /// when the job already finished.
    pub fn cancel_disassembly_job(&self, job_id: &str) -> Result<bool, ApiError> {
        let record = self.job_record(job_id)?;
        let active = {
            let inner = record
                .inner
                .lock()
                .map_err(|_| bad_request("job state unavailable"))?;
            inner.status == "running" || inner.status == "queued"
        };
        if active {
            record
                .cancel
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
        Ok(active)
    }

    /// Finished disassembly DTO for one job, when available.
    pub fn disassembly_job_result(
        &self,
        job_id: &str,
    ) -> Result<Option<DisassemblyDto>, ApiError> {
        let record = self.job_record(job_id)?;
        let inner = record
            .inner
            .lock()
            .map_err(|_| bad_request("job state unavailable"))?;
        Ok(inner.result.clone())
    }

    /// Bounded static intelligence scan over real image facts (names,
    /// strings, mnemonics, sampled section entropy). Indicators are
    /// observations for analyst review, never verdicts.
    pub fn image_intelligence(
        &self,
        image_id: &str,
    ) -> Result<binary_intelligence::IntelligenceReport, ApiError> {
        let detail = self.image_detail(image_id)?;
        let mut limitations: Vec<String> = Vec::new();
        let (mnemonics, disasm_truncated) =
            match self.disassemble(DisassembleRequest {
                image_id: image_id.to_string(),
                mode: "recursive".into(),
                thumb: false,
            }) {
                Ok(disasm) => (
                    disasm
                        .instructions
                        .iter()
                        .map(|instruction| instruction.mnemonic.clone())
                        .collect::<Vec<_>>(),
                    disasm.truncated || disasm.instructions_truncated,
                ),
                Err(error) => {
                    limitations.push(format!(
                        "Disassembly was unavailable for this scan: {}",
                        error.message
                    ));
                    (Vec::new(), false)
                }
            };
        let mut names: Vec<String> = Vec::new();
        for symbol in &detail.symbols {
            names.push(symbol.name.clone());
            if let Some(demangled) = &symbol.demangled {
                names.push(demangled.clone());
            }
        }
        let mut sampled_entropy = false;
        let mut sections = Vec::new();
        for section in detail.sections.iter().take(256) {
            let entropy = if section.file_size > 0 {
                let length = u32::try_from(section.file_size.min(MAX_HEX_WINDOW_BYTES as u64))
                    .unwrap_or(MAX_HEX_WINDOW_BYTES);
                self.image_bytes_window(&ImageBytesWindowRequest {
                    image_id: image_id.to_string(),
                    rva: section.rva.clone(),
                    length,
                })
                .ok()
                .and_then(|window| {
                    if window.bytes.is_empty() {
                        None
                    } else {
                        Some(shannon_entropy(&window.bytes))
                    }
                })
            } else {
                None
            };
            if entropy.is_some() {
                sampled_entropy = true;
            }
            sections.push(binary_intelligence::SectionSignal {
                name: section.name.clone(),
                entropy,
                executable: section.executable,
            });
        }
        let input = binary_intelligence::IntelligenceInput {
            image_id: detail.image.id.clone(),
            names: clamp_intel_items(names),
            mnemonics: clamp_intel_items(mnemonics),
            strings: clamp_intel_items(
                detail.strings.iter().map(|item| item.text.clone()).collect(),
            ),
            sections,
        };
        let mut report = binary_intelligence::IndicatorEngine::new()
            .scan(&input)
            .map_err(|error| bad_request(&error.to_string()))?;
        if sampled_entropy {
            limitations.push(
                "Section entropy was sampled from at most the first 4096 bytes of each section."
                    .into(),
            );
        }
        if detail.symbols_truncated || detail.strings_truncated || disasm_truncated {
            limitations.push(
                "Source pages were bounded or truncated; the scan covers supplied facts only."
                    .into(),
            );
        }
        report.limitations.extend(limitations);
        Ok(report)
    }

    /// Structural diff between two images' candidate functions, built from
    /// real disassembly/detail facts. Truncation of any source page is
    /// carried into the report instead of being hidden.
    pub fn image_diff(
        &self,
        left_image_id: &str,
        right_image_id: &str,
    ) -> Result<binary_diff::DiffReport, ApiError> {
        let (left, left_truncated) = self.diff_snapshot(left_image_id)?;
        let (right, right_truncated) = self.diff_snapshot(right_image_id)?;
        let mut report = binary_diff::DiffEngine
            .compare(&left, &right)
            .map_err(|error| bad_request(&error.to_string()))?;
        report.truncated = left_truncated || right_truncated;
        Ok(report)
    }

    /// Experimental native pseudocode for one known function candidate:
    /// disassemble → lift candidate range to IR → native decompiler.
    /// Unknown entries are rejected; nothing is fabricated for them.
    pub fn image_pseudocode(
        &self,
        image_id: &str,
        entry_rva: &str,
    ) -> Result<PseudocodeDto, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let id = ImageId::from_str(image_id.trim())
            .map_err(|_| bad_request("image_id must be a UUID"))?;
        let entry = parse_rva_value(entry_rva)?;
        let outcome = core
            .disassemble(id, DisassemblyMode::Recursive, false)
            .map_err(ApiError::from)?;
        self.pseudocode_with_outcome(image_id, entry, &outcome)
    }

    fn pseudocode_with_outcome(
        &self,
        image_id: &str,
        entry: u64,
        outcome: &app_core::DisassemblyOutcome,
    ) -> Result<PseudocodeDto, ApiError> {
        let candidate = outcome
            .candidates
            .iter()
            .find(|candidate| candidate.entry_rva.as_u64() == entry)
            .ok_or_else(|| bad_request("entry_rva is not a known function candidate"))?;
        let end = candidate.end_rva.map_or(u64::MAX, |end| end.as_u64());
        let in_range = |rva: u64| rva >= entry && rva < end;
        let instructions: Vec<_> = outcome
            .instructions
            .iter()
            .filter(|instruction| in_range(instruction.address.rva.as_u64()))
            .cloned()
            .collect();
        let entry_addr = instructions
            .iter()
            .find(|instruction| instruction.address.rva.as_u64() == entry)
            .map(|instruction| instruction.address)
            .ok_or_else(|| bad_request("no decoded instruction at entry_rva"))?;
        let blocks: Vec<_> = outcome
            .blocks
            .iter()
            .filter(|block| in_range(block.start_rva.as_u64()))
            .cloned()
            .collect();
        let detail = self.image_detail(image_id)?;
        let provider_id = match detail.image.arch.as_deref() {
            Some(arch) if arch.contains("aarch64") || arch.contains("arm64") => "aarch64",
            Some(arch) if arch.contains("arm") => "arm",
            Some(arch) if arch.contains("mips64") => "mips64",
            Some(arch) if arch.contains("mips") => "mips",
            Some(arch) if arch.contains("riscv") => "riscv64",
            _ => "x86_64",
        };
        let ir = intermediate_representation::lift::lift(
            provider_id,
            &intermediate_representation::lift::LiftInput {
                instructions: &instructions,
                blocks: &blocks,
                entry: entry_addr,
                function_id: shared_types::FunctionId::new(),
                abi: None,
            },
        );
        let (pseudocode, quality) =
            decompiler_native::decompile_native(&ir, Some(outcome.run_id))
                .map_err(ApiError::from)?;
        PseudocodeDto::from_pseudocode(&pseudocode, &quality.diagnostics).map_err(ApiError::from)
    }

    /// Convert one known function candidate to a target language (PLAN-2 P2-04).
    /// Structural rendering of the experimental pseudocode only; output is
    /// labeled experimental and is not presented as recompilation output.
    pub fn image_convert_code(
        &self,
        image_id: &str,
        entry_rva: &str,
        language: &str,
    ) -> Result<ConvertedCodeDto, ApiError> {
        let target = decompiler_native::TargetLanguage::from_id(language)
            .ok_or_else(|| {
                bad_request("language must be one of c, cpp, rust, python, go, ruby")
            })?;
        let pseudo = self.image_pseudocode(image_id, entry_rva)?;
        let mut code = decompiler_native::convert_pseudocode(&pseudo.text, target)
            .map_err(ApiError::from)?;
        if !pseudo.diagnostics.is_empty() {
            let prefix = match target {
                decompiler_native::TargetLanguage::Python
                | decompiler_native::TargetLanguage::Ruby => "#",
                _ => "//",
            };
            code.push_str(&format!("\n{prefix} diagnostics:\n"));
            for diagnostic in pseudo.diagnostics.iter().take(20) {
                let text: String = diagnostic.chars().take(200).collect();
                code.push_str(&format!("{prefix} - {text}\n"));
            }
            if pseudo.diagnostics.len() > 20 {
                code.push_str(&format!(
                    "{prefix} - +{} more\n",
                    pseudo.diagnostics.len() - 20
                ));
            }
        }
        Ok(ConvertedCodeDto {
            entry_rva: pseudo.entry_rva,
            language: target.id().to_string(),
            code,
            experimental: true,
            types_count: pseudo.types.len(),
            variables_count: pseudo.variables.len(),
        })
    }

    /// Convert every known function candidate up to a cap, callees first.
    /// Ordering uses the native C++ BFS-levels kernel over the call graph
    /// extracted from pseudocode call sites; byte-identical bodies are
    /// deduplicated with the native C FNV-1a64 kernel. A native failure
    /// falls back to entry order without dedupe, never to wrong output.
    pub fn image_convert_all(
        &self,
        image_id: &str,
        language: &str,
        max_functions: Option<u64>,
    ) -> Result<ConvertedProgramDto, ApiError> {
        let target = decompiler_native::TargetLanguage::from_id(language)
            .ok_or_else(|| {
                bad_request("language must be one of c, cpp, rust, python, go, ruby")
            })?;
        let cap = max_functions.unwrap_or(64).clamp(1, 64) as usize;
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let id = ImageId::from_str(image_id.trim())
            .map_err(|_| bad_request("image_id must be a UUID"))?;
        let outcome = core
            .disassemble(id, DisassemblyMode::Recursive, false)
            .map_err(ApiError::from)?;
        let mut entries: Vec<u64> = outcome
            .candidates
            .iter()
            .map(|candidate| candidate.entry_rva.as_u64())
            .collect();
        entries.sort_unstable();
        entries.dedup();
        let total = entries.len();
        let considered: Vec<u64> = entries.iter().take(cap).copied().collect();
        let remaining = total - considered.len();
        let mut bodies: Vec<(u64, String, String)> = Vec::new();
        for entry in &considered {
            let pseudo = self.pseudocode_with_outcome(image_id, *entry, &outcome)?;
            let code = decompiler_native::convert_pseudocode(&pseudo.text, target)
                .map_err(ApiError::from)?;
            bodies.push((*entry, pseudo.text, code));
        }
        let index_of: std::collections::HashMap<u64, u32> = considered
            .iter()
            .enumerate()
            .map(|(index, entry)| (*entry, index as u32))
            .collect();
        let mut edge_set = std::collections::HashSet::new();
        for (caller_index, (_, text, _)) in bodies.iter().enumerate() {
            let caller = caller_index as u32;
            let bytes = text.as_bytes();
            let mut i = 0usize;
            while i + 4 <= bytes.len() {
                if &bytes[i..i + 4] == b"sub_" {
                    let start = i + 4;
                    let mut j = start;
                    while j < bytes.len() && (bytes[j] as char).is_ascii_hexdigit() {
                        j += 1;
                    }
                    if j > start {
                        if let Ok(value) = u64::from_str_radix(&text[start..j], 16) {
                            if let Some(&callee) = index_of.get(&value) {
                                if callee != caller {
                                    edge_set.insert((caller, callee));
                                }
                            }
                        }
                    }
                    i = j;
                } else {
                    i += 1;
                }
            }
        }
        let mut edges: Vec<(u32, u32)> = edge_set.into_iter().collect();
        edges.sort_unstable();
        let mut order: Vec<usize> = (0..bodies.len()).collect();
        if bodies.len() > 1 {
            if let Ok(levels) =
                native_probe::probe_bfs_levels(&edges, bodies.len() as u32, 0)
            {
                let key = |index: usize| {
                    levels
                        .get(index)
                        .copied()
                        .flatten()
                        .map(|level| level + 1)
                        .unwrap_or(0)
                };
                order.sort_by(|&a, &b| key(b).cmp(&key(a)).then(a.cmp(&b)));
            }
        }
        let comment_prefix = match target {
            decompiler_native::TargetLanguage::Python
            | decompiler_native::TargetLanguage::Ruby => "#",
            _ => "//",
        };
        let mut seen = std::collections::HashMap::<u64, u64>::new();
        let mut functions: Vec<String> = Vec::new();
        let mut parts: Vec<String> = Vec::new();
        let mut deduplicated = 0usize;
        for index in order {
            let (entry, _, code) = &bodies[index];
            let fingerprint = native_probe::probe_fnv1a64(code.as_bytes()).unwrap_or(0);
            if fingerprint != 0 {
                if let Some(first) = seen.get(&fingerprint) {
                    deduplicated += 1;
                    parts.push(format!(
                        "{comment_prefix} duplicate of sub_{first:x} omitted (identical body)"
                    ));
                    continue;
                }
                seen.insert(fingerprint, *entry);
            }
            functions.push(format!("{entry:#x}"));
            parts.push(code.trim_end().to_string());
        }
        let converted = functions.len();
        let mut full = parts.join("\n\n");
        full.push_str(&format!(
            "\n\n{comment_prefix} RAVEL whole-program conversion: {converted} converted, {deduplicated} deduplicated, {remaining} remaining (cap {cap}).\n"
        ));
        Ok(ConvertedProgramDto {
            language: target.id().to_string(),
            code: full,
            functions,
            deduplicated,
            remaining,
            experimental: true,
        })
    }

    /// Stored function candidates for one image (PLAN-2 P2-02.001).
    pub fn image_functions(
        &self,
        image_id: &str,
    ) -> Result<Vec<FunctionCandidateDto>, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let id = ImageId::from_str(image_id.trim())
            .map_err(|_| bad_request("image_id must be a UUID"))?;
        let records = core.list_functions(id).map_err(ApiError::from)?;
        Ok(records
            .into_iter()
            .map(|record| FunctionCandidateDto {
                entry_rva: hex_addr(record.entry_rva.as_u64()),
                end_rva: record.end_rva.map(|end| hex_addr(end.as_u64())),
                name: record.name,
                confidence: confidence_label(record.confidence).to_string(),
                rationale: record.rationale,
            })
            .collect())
    }

    /// Cross-references pointing at one target RVA (PLAN-2 P2-02.002).
    pub fn image_xrefs(
        &self,
        image_id: &str,
        target_rva: &str,
    ) -> Result<XrefListDto, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let id = ImageId::from_str(image_id.trim())
            .map_err(|_| bad_request("image_id must be a UUID"))?;
        let target = parse_rva_value(target_rva)?;
        let rows = core
            .list_xrefs(id, Some(shared_types::Rva(target)), 5001)
            .map_err(ApiError::from)?;
        let total = rows.len();
        let truncated = total > 200;
        Ok(XrefListDto {
            target_rva: hex_addr(target),
            xrefs: rows
                .into_iter()
                .take(200)
                .map(|row| XrefDto {
                    from_rva: hex_addr(row.from_rva.as_u64()),
                    to_rva: row.to_rva.map(|value| hex_addr(value.as_u64())),
                    kind: row.kind,
                    confidence: confidence_label(row.meta.confidence).to_string(),
                    rationale: row.meta.rationale,
                })
                .collect(),
            total,
            truncated,
        })
    }

    /// Analyst annotations for one image, optionally filtered by RVA.
    pub fn image_annotations(
        &self,
        image_id: &str,
        rva: Option<&str>,
    ) -> Result<Vec<AnnotationDto>, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let id = ImageId::from_str(image_id.trim())
            .map_err(|_| bad_request("image_id must be a UUID"))?;
        let filter = match rva {
            Some(value) if !value.trim().is_empty() => {
                Some(shared_types::Rva(parse_rva_value(value)?))
            }
            _ => None,
        };
        let rows = core
            .list_annotations(id, filter, 200)
            .map_err(ApiError::from)?;
        Ok(rows
            .into_iter()
            .map(|row| AnnotationDto {
                rva: hex_addr(row.rva.as_u64()),
                kind: row.kind,
                body: row.body,
                actor: row.actor,
                created_at_ms: row.created_at_ms,
            })
            .collect())
    }

    /// Persist one analyst annotation (comment, note, or bookmark).
    pub fn add_annotation(
        &self,
        image_id: &str,
        rva: &str,
        kind: &str,
        body: &str,
    ) -> Result<AnnotationDto, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let id = ImageId::from_str(image_id.trim())
            .map_err(|_| bad_request("image_id must be a UUID"))?;
        let target = parse_rva_value(rva)?;
        if !matches!(kind, "comment" | "note" | "bookmark") {
            return Err(bad_request("kind must be comment, note, or bookmark"));
        }
        let body = body.trim();
        if body.is_empty() || body.chars().count() > 2000 {
            return Err(bad_request("body must be 1..=2000 characters"));
        }
        let record = AnnotationRecord {
            image_id: id,
            rva: shared_types::Rva(target),
            kind: kind.to_string(),
            body: body.to_string(),
            actor: "analyst".to_string(),
            created_at_ms: shared_types::now_ms(),
        };
        core.add_annotation(record.clone()).map_err(ApiError::from)?;
        Ok(AnnotationDto {
            rva: hex_addr(record.rva.as_u64()),
            kind: record.kind,
            body: record.body,
            actor: record.actor,
            created_at_ms: record.created_at_ms,
        })
    }

    /// Call graph over stored function candidates (PLAN-2 P2-02.003).
    /// Runs recursive disassembly first when no functions are stored yet.
    /// Levels come from the native C++ BFS kernel; failure falls back to
    /// entry order with null levels rather than wrong levels.
    pub fn image_call_graph(
        &self,
        image_id: &str,
    ) -> Result<CallGraphDto, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let id = ImageId::from_str(image_id.trim())
            .map_err(|_| bad_request("image_id must be a UUID"))?;
        let mut functions = core.list_functions(id).map_err(ApiError::from)?;
        if functions.is_empty() {
            self.disassemble(DisassembleRequest {
                image_id: image_id.to_string(),
                mode: "recursive".to_string(),
                thumb: false,
            })?;
            functions = core.list_functions(id).map_err(ApiError::from)?;
        }
        functions.sort_by_key(|record| record.entry_rva.as_u64());
        let total_nodes = functions.len();
        let capped: Vec<_> = functions.into_iter().take(200).collect();
        let index_of: std::collections::HashMap<u64, u32> = capped
            .iter()
            .enumerate()
            .map(|(index, record)| (record.entry_rva.as_u64(), index as u32))
            .collect();
        let xrefs = core.list_xrefs(id, None, 5000).map_err(ApiError::from)?;
        let unresolved_indirect_count = xrefs
            .iter()
            .filter(|row| row.kind == "indirect-site")
            .count();
        let mut edge_set = std::collections::BTreeSet::new();
        for xref in &xrefs {
            if xref.kind != "call" && xref.kind != "jump" {
                continue;
            }
            let Some(to_rva) = xref.to_rva else { continue };
            if let (Some(&from_index), Some(&to_index)) = (
                index_of.get(&xref.from_rva.as_u64()),
                index_of.get(&to_rva.as_u64()),
            ) {
                edge_set.insert((from_index, to_index, xref.kind.clone()));
            }
        }
        let mut edges: Vec<(u32, u32, String)> = edge_set.into_iter().collect();
        let truncated_edges = edges.len() > 2000;
        edges.truncate(2000);
        let entry_index = self
            .image_detail(image_id)
            .ok()
            .and_then(|detail| detail.image.entry_rva)
            .and_then(|value| parse_rva_value(&value).ok())
            .and_then(|entry| index_of.get(&entry).copied())
            .unwrap_or(0);
        let levels: Vec<Option<u32>> =
            if capped.is_empty() {
                Vec::new()
            } else {
                native_probe::probe_bfs_levels(
                    &edges
                        .iter()
                        .map(|(from, to, _)| (*from, *to))
                        .collect::<Vec<_>>(),
                    capped.len() as u32,
                    entry_index,
                )
                .unwrap_or_else(|_| vec![None; capped.len()])
            };
        let nodes: Vec<CallGraphNodeDto> = capped
            .iter()
            .enumerate()
            .map(|(index, record)| CallGraphNodeDto {
                entry_rva: hex_addr(record.entry_rva.as_u64()),
                name: record.name.clone(),
                level: levels.get(index).copied().flatten(),
            })
            .collect();
        let edge_dtos: Vec<CallGraphEdgeDto> = edges
            .into_iter()
            .map(|(from, to, kind)| CallGraphEdgeDto {
                from_rva: hex_addr(capped[from as usize].entry_rva.as_u64()),
                to_rva: hex_addr(capped[to as usize].entry_rva.as_u64()),
                kind,
            })
            .collect();
        Ok(CallGraphDto {
            nodes,
            edges: edge_dtos,
            unresolved_indirect_count,
            truncated: total_nodes > 200 || truncated_edges,
        })
    }

    fn diff_snapshot(
        &self,
        image_id: &str,
    ) -> Result<(binary_diff::BinarySnapshot, bool), ApiError> {
        let detail = self.image_detail(image_id)?;
        let disasm = self.disassemble(DisassembleRequest {
            image_id: image_id.to_string(),
            mode: "recursive".into(),
            thumb: false,
        })?;
        let mut truncated = disasm.truncated
            || disasm.instructions_truncated
            || disasm.blocks_truncated
            || detail.strings_truncated;
        let parse = |value: &str| {
            u64::from_str_radix(value.trim().trim_start_matches("0x"), 16).ok()
        };
        let strings: Vec<(u64, String)> = detail
            .strings
            .iter()
            .filter_map(|item| parse(&item.rva).map(|rva| (rva, item.text.clone())))
            .collect();
        let mut functions = Vec::new();
        for candidate in &disasm.candidates {
            let Some(entry) = parse(&candidate.entry_rva) else {
                continue;
            };
            let end = candidate
                .end_rva
                .as_deref()
                .and_then(parse)
                .unwrap_or(u64::MAX);
            let in_range = |rva: u64| rva >= entry && rva < end;
            let mut tokens: Vec<String> = Vec::new();
            let mut call_targets: Vec<String> = Vec::new();
            for instruction in &disasm.instructions {
                let Some(rva) = parse(&instruction.rva) else {
                    continue;
                };
                if !in_range(rva) {
                    continue;
                }
                if tokens.len() < binary_diff::MAX_FINGERPRINT_TOKENS {
                    tokens.push(instruction.mnemonic.clone());
                } else {
                    truncated = true;
                }
                if instruction.flow == "call" {
                    if let Some(target) = &instruction.branch_target {
                        call_targets.push(target.clone());
                    }
                }
            }
            let blocks: Vec<&BlockDto> = disasm
                .blocks
                .iter()
                .filter(|block| parse(&block.start_rva).is_some_and(in_range))
                .collect();
            let local_index: std::collections::BTreeMap<String, usize> = blocks
                .iter()
                .enumerate()
                .map(|(index, block)| (block.start_rva.clone(), index))
                .collect();
            let mut cfg_edges = Vec::new();
            for (from, block) in blocks.iter().enumerate() {
                for successor in &block.successors {
                    if let Some(to) = local_index.get(successor) {
                        cfg_edges.push((from as u32, *to as u32));
                    }
                }
            }
            let string_refs: Vec<String> = strings
                .iter()
                .filter(|(rva, _)| in_range(*rva))
                .map(|(_, text)| truncate_bytes(text, binary_diff::MAX_REF_BYTES))
                .collect();
            functions.push(binary_diff::FunctionSnapshot {
                function_id: format!("fn:{entry:#x}"),
                entry_rva: hex_addr(entry),
                name: candidate.name.clone(),
                instruction_tokens: tokens,
                cfg_edges,
                string_refs,
                call_targets,
            });
        }
        Ok((
            binary_diff::BinarySnapshot {
                image_id: detail.image.id.clone(),
                sha256: Some(detail.image.sha256.clone()),
                functions,
            },
            truncated,
        ))
    }

    /// Current release evidence snapshot.
    ///
    /// No artifact repository or signing verifier is injected into this facade
    /// yet, so the honest result is an unavailable promotion snapshot with all
    /// mandatory gates explicitly unassessed.
    pub fn release_status(&self) -> ReleaseStatusDto {
        let ping = self.ping();
        ReleaseStatusDto {
            api_version: ping.api_version,
            app_version: ping.app_version,
            channel: "unassigned".into(),
            promotion_status: "unavailable".into(),
            artifact_count: 0,
            gates: [
                "platform.matrix",
                "security.audit",
                "signer.verification",
                "package.install_upgrade_uninstall",
                "differential.accuracy",
            ]
            .into_iter()
            .map(|id| ReleaseGateDto {
                id: id.into(),
                mandatory: true,
                status: match release_engineering::GateStatus::Unavailable {
                    release_engineering::GateStatus::Passed => "passed",
                    release_engineering::GateStatus::Failed => "failed",
                    release_engineering::GateStatus::Waived => "waived",
                    release_engineering::GateStatus::Unavailable => "unavailable",
                }
                .into(),
                evidence: Vec::new(),
                waiver_present: false,
            })
            .collect(),
            disclosure:
                "No verified release artifact or gate evidence is attached; this is not a release assertion."
                    .into(),
        }
    }

    /// Current first-run/onboarding capability snapshot.
    pub fn onboarding_status(&self) -> OnboardingStatusDto {
        let ping = self.ping();
        let project = self.core.as_ref().and_then(|core| dto_of(core).ok());
        let project_open = project.is_some();
        OnboardingStatusDto {
            backend_state: "available".into(),
            app_version: ping.app_version,
            api_version: ping.api_version,
            schema_version: project.as_ref().map(|project| project.schema_version),
            project_open,
            project_name: project.map(|project| project.name),
            ai_provider_state: "not_assessed".into(),
            sample_project_state: "unavailable".into(),
            next_step: if project_open {
                "Import a binary or open an existing image to begin analysis.".into()
            } else {
                "Create or open a project directory to begin.".into()
            },
        }
    }

    /// Validate and preview a case bundle without persisting it.
    pub fn case_bundle_preview(
        &self,
        req: &CaseBundlePreviewRequest,
    ) -> Result<CaseBundlePreviewDto, ApiError> {
        if self.core.is_none() {
            return Err(no_project_error());
        }
        let bundle = self.build_case_bundle(req)?;
        Ok(Self::case_bundle_dto(
            bundle,
            false,
            "Preview only: validated and redacted in memory; no case file was written.",
        ))
    }

    /// Validate, export, and atomically save a case bundle under the open
    /// project's `exports/cases/` directory.
    pub fn save_case_bundle(
        &self,
        req: &CaseBundlePreviewRequest,
    ) -> Result<CaseBundlePreviewDto, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        validate_case_id(&req.case_id)?;
        let bundle = self.build_case_bundle(req)?;
        let json = bundle
            .to_json()
            .map_err(|error| case_bundle_error(error, req.entries.len() as u64))?;
        let path = self.case_bundle_path(&req.case_id)?;
        let Some(dir) = path.parent() else {
            return Err(bad_request("case bundle path has no parent directory"));
        };
        std::fs::create_dir_all(dir)
            .map_err(|error| ApiError::from(RavelError::Store(error.to_string())))?;
        let temp_path = dir.join(format!(
            ".{}.{}.tmp-{}",
            req.case_id,
            bundle.integrity.get(..12).unwrap_or(&bundle.integrity),
            std::process::id()
        ));
        std::fs::write(&temp_path, json.as_bytes())
            .map_err(|error| ApiError::from(RavelError::Store(error.to_string())))?;
        if let Err(error) = std::fs::rename(&temp_path, &path) {
            let _ = std::fs::remove_file(&temp_path);
            return Err(ApiError::from(RavelError::Store(error.to_string())));
        }
        let _ = core.record_audit(
            &AuditEvent::new("analyst", "case.save", "ok").with_tier(2),
        );
        Ok(Self::case_bundle_dto(
            bundle,
            true,
            "Saved and integrity-verified under project exports/cases/.",
        ))
    }

    /// Load and verify a previously saved case bundle by case id.
    pub fn load_case_bundle(
        &self,
        case_id: &str,
    ) -> Result<CaseBundlePreviewDto, ApiError> {
        if self.core.is_none() {
            return Err(no_project_error());
        }
        validate_case_id(case_id)?;
        let path = self.case_bundle_path(case_id)?;
        let text = std::fs::read_to_string(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                ApiError::from(RavelError::NotFound {
                    what: "case bundle",
                    id: case_id.to_owned(),
                })
            } else {
                ApiError::from(RavelError::Store(error.to_string()))
            }
        })?;
        let bundle = case_bundle::CaseBundle::from_json(&text)
            .map_err(|error| case_bundle_error(error, text.len() as u64))?;
        Ok(Self::case_bundle_dto(
            bundle,
            true,
            "Loaded from project exports/cases/ and integrity-verified on read.",
        ))
    }

    fn build_case_bundle(
        &self,
        req: &CaseBundlePreviewRequest,
    ) -> Result<case_bundle::CaseBundle, ApiError> {
        let mut entries = Vec::with_capacity(req.entries.len());
        for entry in &req.entries {
            let confidence = match entry.confidence.trim().to_ascii_lowercase().as_str() {
                "high" => case_bundle::EvidenceConfidence::High,
                "medium" => case_bundle::EvidenceConfidence::Medium,
                "low" => case_bundle::EvidenceConfidence::Low,
                "unknown" => case_bundle::EvidenceConfidence::Unknown,
                other => {
                    return Err(bad_request(&format!(
                        "confidence must be high, medium, low, or unknown; got {other:?}"
                    )))
                }
            };
            entries.push(case_bundle::EvidenceEntry {
                id: entry.id.clone(),
                claim: entry.claim.clone(),
                confidence,
                provenance: case_bundle::Provenance {
                    source: entry.provenance.source.clone(),
                    locator: entry.provenance.locator.clone(),
                },
            });
        }
        case_bundle::CaseBundle::export(
            &req.case_id,
            req.notebook_revision,
            entries,
            &req.redaction_tokens,
            case_bundle::CaseLimits::default(),
        )
        .map_err(|error| case_bundle_error(error, req.entries.len() as u64))
    }

    fn case_bundle_dto(
        bundle: case_bundle::CaseBundle,
        persisted: bool,
        disclosure: &str,
    ) -> CaseBundlePreviewDto {
        CaseBundlePreviewDto {
            entry_count: bundle.entries.len(),
            case_id: bundle.case_id,
            schema_revision: bundle.schema_revision,
            notebook_revision: bundle.notebook_revision,
            entries: bundle
                .entries
                .iter()
                .map(|entry| EvidenceEntryDto {
                    id: entry.id.clone(),
                    claim: entry.claim.clone(),
                    confidence: entry.confidence.to_string(),
                    provenance: EvidenceProvenanceDto {
                        source: entry.provenance.source.clone(),
                        locator: entry.provenance.locator.clone(),
                    },
                })
                .collect(),
            integrity: bundle.integrity,
            export_ready: true,
            persisted,
            disclosure: disclosure.into(),
        }
    }

    fn case_bundle_path(&self, case_id: &str) -> Result<PathBuf, ApiError> {
        let core = self.core.as_ref().ok_or_else(|| no_project_error())?;
        let root = core.store().dir();
        if root == Path::new(":memory:") {
            return Err(ApiError::from(RavelError::Unsupported {
                feature: "case bundle persistence".into(),
                reason: "in-memory projects have no exports directory".into(),
            }));
        }
        Ok(root
            .join("exports")
            .join("cases")
            .join(format!("{case_id}.json")))
    }

    /// Whether a project is open.
    pub fn has_project(&self) -> bool {
        self.core.is_some()
    }

    /// Persist an adapter-originated audit event when a project is open.
    /// Session-level events before project open remain available to the
    /// adapter's in-memory sink and are not silently written to another
    /// project.
    pub fn record_external_audit(&self, event: &AuditEvent) -> Result<(), ApiError> {
        if let Some(core) = &self.core {
            core.record_audit(event).map_err(ApiError::from)?;
        }
        Ok(())
    }

    /// Access the core (tests only; not part of the wire surface).
    #[cfg(test)]
    pub(crate) fn core(&self) -> Option<&AppCore> {
        self.core.as_ref()
    }
}

fn validate_case_id(case_id: &str) -> Result<(), ApiError> {
    if case_id.is_empty()
        || case_id.len() > 128
        || case_id == "."
        || case_id == ".."
        || case_id.contains("..")
        || !case_id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'))
    {
        return Err(bad_request(
            "case_id must be 1..128 chars of [A-Za-z0-9._-] without traversal",
        ));
    }
    Ok(())
}

fn case_bundle_error(error: case_bundle::CaseError, observed: u64) -> ApiError {
    match error {
        case_bundle::CaseError::EvidenceLimit => ApiError::from(RavelError::Limit {
            resource: "case_bundle",
            limit: case_bundle::CaseLimits::default().max_entries as u64,
            observed,
        }),
        other => bad_request(&other.to_string()),
    }
}

fn dto_of(core: &AppCore) -> Result<ProjectDto, ApiError> {
    let info = core.info().map_err(ApiError::from)?;
    Ok(ProjectDto {
        id: info.project.id.to_string(),
        name: info.project.name,
        created_at_ms: info.project.created_at_ms,
        schema_version: info.schema_version,
        integrity_ok: info.integrity_ok,
        dir: core.store().dir().to_string_lossy().into_owned(),
    })
}

fn hex_addr(v: u64) -> String {
    format!("{v:#x}")
}

fn confidence_label(c: Confidence) -> &'static str {
    match c {
        Confidence::Confirmed => "confirmed",
        Confidence::High => "high",
        Confidence::Medium => "medium",
        Confidence::Low => "low",
        Confidence::Unknown => "unknown",
    }
}

/// Classify sections into regions for the views (PLAN-2 P2-01.01).
/// Executable sections are code; known data kinds are data; everything
/// else stays unknown. An entry point inside a non-code region carves a
/// bounded code region of 4096 bytes from the entry (source `entry`), so
/// entry-first windows never depend on section naming alone.
fn build_regions(sections: &[SectionDto], entry_rva: Option<u64>) -> Vec<RegionDto> {
    let mut numeric: Vec<(u64, u64, String, String)> = Vec::new();
    for section in sections {
        let start = parse_rva_value(&section.rva).unwrap_or(0);
        let size = if section.vsize > 0 {
            section.vsize
        } else {
            section.file_size
        };
        if size == 0 {
            continue;
        }
        let kind = if section.executable {
            "code"
        } else {
            match section.kind.to_ascii_lowercase().as_str() {
                "data" | "rodata" | "bss" | "rdata" => "data",
                _ => "unknown",
            }
        };
        numeric.push((
            start,
            start.saturating_add(size),
            kind.to_string(),
            "section".to_string(),
        ));
    }
    numeric.sort_by_key(|(start, _, _, _)| *start);
    if let Some(entry) = entry_rva {
        let mut carved: Vec<(u64, u64, String, String)> = Vec::new();
        for (start, end, kind, source) in numeric {
            if entry > start && entry < end && kind != "code" {
                if entry > start {
                    carved.push((start, entry, kind.clone(), source.clone()));
                }
                let code_end = entry.saturating_add(4096).min(end);
                carved.push((entry, code_end, "code".to_string(), "entry".to_string()));
                if code_end < end {
                    carved.push((code_end, end, kind, source));
                }
            } else {
                carved.push((start, end, kind, source));
            }
        }
        numeric = carved;
    }
    numeric
        .into_iter()
        .map(|(start, end, kind, source)| RegionDto {
            start_rva: hex_addr(start),
            end_rva: hex_addr(end),
            kind,
            source,
        })
        .collect()
}

fn parse_disassembly_mode(
    mode: &str,
) -> Result<(DisassemblyMode, &'static str), ApiError> {
    match mode.trim().to_lowercase().as_str() {
        "recursive" => Ok((DisassemblyMode::Recursive, "recursive")),
        "linear" => Ok((DisassemblyMode::Linear, "linear")),
        other => Err(bad_request(&format!(
            "mode must be \"recursive\" or \"linear\", got {other:?}"
        ))),
    }
}

fn parse_rva_value(s: &str) -> Result<u64, ApiError> {
    let t = s.trim();
    let value = if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16)
    } else {
        t.parse::<u64>()
    };
    value.map_err(|_| bad_request(&format!("rva {s:?} is not a valid integer")))
}

fn parse_u64_flexible(s: &str) -> Result<u64, ApiError> {
    let t = s.trim();
    let value = if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16)
    } else {
        t.parse::<u64>()
    };
    value.map_err(|_| bad_request(&format!("raw_base {s:?} is not a valid integer")))
}

fn truncate_bytes(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_owned()
}

fn clamp_intel_items(items: Vec<String>) -> Vec<String> {
    items
        .into_iter()
        .take(binary_intelligence::MAX_INPUT_ITEMS)
        .map(|item| truncate_bytes(&item, binary_intelligence::MAX_INPUT_STRING_BYTES))
        .collect()
}

fn shannon_entropy(bytes: &[u8]) -> f32 {
    if bytes.is_empty() {
        return 0.0;
    }
    // Engine round 3: the native C++ entropy kernel is the production
    // path; the histogram math below remains as an exact fallback.
    if let Ok(milli) = native_probe::probe_entropy_milli(bytes) {
        return milli as f32 / 1000.0;
    }
    shannon_entropy_rust(bytes)
}

fn shannon_entropy_rust(bytes: &[u8]) -> f32 {
    if bytes.is_empty() {
        return 0.0;
    }
    let mut counts = [0u64; 256];
    for byte in bytes {
        counts[usize::from(*byte)] += 1;
    }
    let len = bytes.len() as f64;
    let entropy: f64 = counts
        .iter()
        .filter(|count| **count > 0)
        .map(|count| {
            let p = *count as f64 / len;
            -p * p.log2()
        })
        .sum();
    entropy as f32
}

fn no_project_error() -> ApiError {
    ApiError::from(RavelError::NotFound {
        what: "open project",
        id: "none".into(),
    })
}

fn bad_request(msg: &str) -> ApiError {
    ApiError::from(RavelError::Parse {
        kind: "request".into(),
        offset: None,
        msg: msg.to_string(),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("ravel-services-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn ping_without_project() {
        let svc = AppServices::new();
        let p = svc.ping();
        assert_eq!(p.api_version, API_VERSION);
        assert!(!p.project_open);
        assert_eq!(p.schema_version, None);
        assert!(svc.current_project().is_err());
    }

    #[test]
    fn create_open_close_flow() {
        let dir = temp_dir("flow");
        let mut svc = AppServices::new();
        let dto = svc
            .create_project(CreateProjectRequest {
                dir: dir.to_string_lossy().into_owned(),
                name: "svc-demo".into(),
            })
            .expect("create");
        assert_eq!(dto.name, "svc-demo");
        assert_eq!(dto.schema_version, 3);
        assert!(dto.integrity_ok);
        assert!(svc.has_project());
        assert_eq!(svc.current_project().expect("current").id, dto.id);
        // Audit row recorded by create.
        let core = svc.core().expect("core");
        assert_eq!(core.store().list_audit(5).expect("audit").len(), 1);

        assert!(svc.close_project());
        assert!(!svc.close_project());

        let dto2 = svc
            .open_project(OpenProjectRequest {
                dir: dir.to_string_lossy().into_owned(),
            })
            .expect("reopen");
        assert_eq!(dto2.id, dto.id);
        let ping = svc.ping();
        assert!(ping.project_open);
        assert_eq!(ping.schema_version, Some(3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_list_and_detail_flow() {
        let dir = temp_dir("importsvc");
        let mut svc = AppServices::new();
        // No project: NOT_FOUND.
        let e = svc
            .import_binary(ImportBinaryRequest {
                path: "/tmp/x".into(),
                raw_base: None,
                raw_arch: None,
            })
            .expect_err("no project");
        assert_eq!(e.code.as_str(), "NOT_FOUND");

        svc.create_project(CreateProjectRequest {
            dir: dir.to_string_lossy().into_owned(),
            name: "import-demo".into(),
        })
        .expect("create");

        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/bin/hello-elf.o")
            .to_string_lossy()
            .into_owned();
        let imported = svc
            .import_binary(ImportBinaryRequest {
                path: fixture,
                raw_base: None,
                raw_arch: None,
            })
            .expect("import");
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].format, "elf");
        assert!(imported[0].symbols_count >= 1);

        let list = svc.list_images().expect("list");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, imported[0].id);
        assert_eq!(list[0].symbols_count as usize, imported[0].symbols_count);

        let detail = svc.image_detail(&imported[0].id).expect("detail");
        assert_eq!(detail.image.id, imported[0].id);
        assert!(!detail.sections.is_empty());
        assert!(
            detail.symbols.iter().any(|s| s.name == "main"),
            "main in detail symbols"
        );
        assert_eq!(detail.symbols_total as usize, imported[0].symbols_count);
        assert!(!detail.symbols_truncated);

        // Bad image id is a PARSE request error, missing UUID is NOT_FOUND.
        let e = svc.image_detail("not-a-uuid").expect_err("bad id");
        assert_eq!(e.code.as_str(), "PARSE");
        let e = svc
            .image_detail(&shared_types::ImageId::new().to_string())
            .expect_err("missing image");
        assert_eq!(e.code.as_str(), "NOT_FOUND");

        // Bad raw_base is rejected before touching the loader.
        let e = svc
            .import_binary(ImportBinaryRequest {
                path: "/tmp/whatever".into(),
                raw_base: Some("banana".into()),
                raw_arch: Some("arm".into()),
            })
            .expect_err("bad raw base");
        assert_eq!(e.code.as_str(), "PARSE");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn image_bytes_window_translates_rva_and_clamps() {
        let dir = temp_dir("hexwindow");
        let mut svc = AppServices::new();
        svc.create_project(CreateProjectRequest {
            dir: dir.to_string_lossy().into_owned(),
            name: "hex-demo".into(),
        })
        .expect("create");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/bin/hello-elf");
        let imported = svc
            .import_binary(ImportBinaryRequest {
                path: fixture.to_string_lossy().into_owned(),
                raw_base: None,
                raw_arch: None,
            })
            .expect("import");
        let image_id = imported[0].id.clone();
        let detail = svc.image_detail(&image_id).expect("detail");
        let text = detail
            .sections
            .iter()
            .find(|section| section.name == ".text")
            .expect(".text section");
        let parse_hex = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).expect("hex");
        let text_rva = parse_hex(&text.rva);

        let win = svc
            .image_bytes_window(&ImageBytesWindowRequest {
                image_id: image_id.clone(),
                rva: text.rva.clone(),
                length: 16,
            })
            .expect("window");
        assert_eq!(win.bytes.len(), 16);
        assert_eq!(win.offset, text.file_off);
        assert!(!win.truncated);
        assert_eq!(win.total_bytes, detail.image.size_bytes);
        let file_bytes = std::fs::read(&fixture).expect("fixture bytes");
        let start = text.file_off as usize;
        assert_eq!(win.bytes.as_slice(), &file_bytes[start..start + 16]);

        let tail_rva = format!("{:#x}", text_rva + text.file_size - 4);
        let tail = svc
            .image_bytes_window(&ImageBytesWindowRequest {
                image_id: image_id.clone(),
                rva: tail_rva,
                length: 16,
            })
            .expect("tail window");
        assert_eq!(tail.bytes.len(), 4);
        assert!(tail.truncated);

        let zero_len = svc
            .image_bytes_window(&ImageBytesWindowRequest {
                image_id: image_id.clone(),
                rva: text.rva.clone(),
                length: 0,
            })
            .expect_err("zero length");
        assert_eq!(zero_len.code.as_str(), "PARSE");
        let huge_len = svc
            .image_bytes_window(&ImageBytesWindowRequest {
                image_id: image_id.clone(),
                rva: text.rva.clone(),
                length: 4097,
            })
            .expect_err("oversized length");
        assert_eq!(huge_len.code.as_str(), "PARSE");
        let bad_rva = svc
            .image_bytes_window(&ImageBytesWindowRequest {
                image_id: image_id.clone(),
                rva: "0xZZ".into(),
                length: 16,
            })
            .expect_err("bad rva");
        assert_eq!(bad_rva.code.as_str(), "PARSE");
        let outside = svc
            .image_bytes_window(&ImageBytesWindowRequest {
                image_id: image_id.clone(),
                rva: "0xdead000".into(),
                length: 16,
            })
            .expect_err("rva outside sections");
        assert_eq!(outside.code.as_str(), "PARSE");
        let missing = svc
            .image_bytes_window(&ImageBytesWindowRequest {
                image_id: shared_types::ImageId::new().to_string(),
                rva: text.rva.clone(),
                length: 16,
            })
            .expect_err("missing image");
        assert_eq!(missing.code.as_str(), "NOT_FOUND");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn imported_hello(tag: &str) -> (AppServices, String) {
        let dir = temp_dir(tag);
        let mut svc = AppServices::new();
        svc.create_project(CreateProjectRequest {
            dir: dir.to_string_lossy().into_owned(),
            name: format!("{tag}-demo"),
        })
        .expect("create");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/bin/hello-elf");
        let imported = svc
            .import_binary(ImportBinaryRequest {
                path: fixture.to_string_lossy().into_owned(),
                raw_base: None,
                raw_arch: None,
            })
            .expect("import");
        (svc, imported[0].id.clone())
    }

    #[test]
    fn intelligence_scan_uses_real_image_facts() {
        let (svc, image_id) = imported_hello("intel");
        let report = svc.image_intelligence(&image_id).expect("intelligence");
        assert_eq!(report.image_id, image_id);
        assert!(report.disclosure.contains("not malware"));
        assert!(report
            .indicators
            .iter()
            .all(|indicator| indicator.requires_analyst_review));
        assert!(report
            .limitations
            .iter()
            .any(|note| note.contains("sampled") || note.contains("bounded") || note.contains("truncated")),
            "limitations must disclose sampling/bounds: {:?}", report.limitations);
    }

    #[test]
    fn diff_of_image_against_itself_is_all_unchanged() {
        let (svc, image_id) = imported_hello("imgdiff");
        let report = svc.image_diff(&image_id, &image_id).expect("diff");
        assert_eq!(report.left_image_id, image_id);
        assert_eq!(report.right_image_id, image_id);
        assert_eq!(report.algorithm, "structural-cfg-v1");
        assert!(!report.functions.is_empty(), "candidates must become diff rows");
        assert!(report
            .functions
            .iter()
            .all(|diff| diff.kind == binary_diff::FunctionChangeKind::Unchanged));
    }

    #[test]
    fn pseudocode_renders_for_known_candidate_only() {
        let (svc, image_id) = imported_hello("pseudo");
        let disasm = svc
            .disassemble(DisassembleRequest {
                image_id: image_id.clone(),
                mode: "recursive".into(),
                thumb: false,
            })
            .expect("disassemble");
        let main = disasm
            .candidates
            .iter()
            .find(|candidate| candidate.name.as_deref() == Some("main"))
            .expect("main candidate");
        let dto = svc
            .image_pseudocode(&image_id, &main.entry_rva)
            .expect("pseudocode for main");
        assert_eq!(dto.entry_rva, main.entry_rva);
        assert!(dto.text.contains("function sub_"), "native renderer header: {}", dto.text);
        assert!(dto.experimental);

        assert!(svc.image_pseudocode(&image_id, "0x9999").is_err());
    }

    #[test]
    #[test]
    fn build_regions_classifies_sections_and_carves_entry() {
        let section = |name: &str, rva: &str, vsize: u64, kind: &str, executable: bool| SectionDto {
            name: name.to_string(),
            rva: rva.to_string(),
            vsize,
            file_off: 0,
            file_size: vsize,
            perms: 0,
            kind: kind.to_string(),
            executable,
        };
        let regions = build_regions(
            &[
                section(".text", "0x1000", 0x8000, "text", true),
                section(".data", "0x9000", 0x4000, "data", false),
                section(".rsrc", "0xd000", 0x1000, "rsrc", false),
            ],
            Some(0xa000),
        );
        assert_eq!(regions.len(), 5, "{regions:?}");
        assert_eq!(regions[0].kind, "code");
        assert_eq!(regions[0].source, "section");
        assert_eq!(regions[1].kind, "data");
        assert_eq!(regions[1].end_rva, "0xa000");
        assert_eq!(regions[2].kind, "code");
        assert_eq!(regions[2].source, "entry");
        assert_eq!(regions[2].start_rva, "0xa000");
        assert_eq!(regions[2].end_rva, "0xb000");
        assert_eq!(regions[3].kind, "data");
        assert_eq!(regions[3].start_rva, "0xb000");
        assert_eq!(regions[3].end_rva, "0xd000");
        assert_eq!(regions[4].kind, "unknown");
        assert_eq!(regions[4].start_rva, "0xd000");
    }

    #[test]
    fn disassemble_flow() {
        let dir = temp_dir("disasm");
        let mut svc = AppServices::new();
        svc.create_project(CreateProjectRequest {
            dir: dir.to_string_lossy().into_owned(),
            name: "disasm-demo".into(),
        })
        .expect("create");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/bin/hello-elf")
            .to_string_lossy()
            .into_owned();
        let imported = svc
            .import_binary(ImportBinaryRequest {
                path: fixture,
                raw_base: None,
                raw_arch: None,
            })
            .expect("import");
        let image_id = imported[0].id.clone();

        let dto = svc
            .disassemble(DisassembleRequest {
                image_id: image_id.clone(),
                mode: "recursive".into(),
                thumb: false,
            })
            .expect("disassemble");
        assert_eq!(dto.image_id, image_id);
        assert_eq!(dto.mode, "recursive");
        assert!(dto.instruction_total > 10);
        assert!(!dto.instructions.is_empty());
        assert_eq!(
            dto.instructions[0].rva, "0x1050",
            "recursive window starts at the fixture entry point, not at RVA 0"
        );
        assert!(
            dto.candidates.iter().any(|c| c.name.as_deref() == Some("main")),
            "main candidate: {:?}",
            dto.candidates.iter().take(5).collect::<Vec<_>>()
        );
        assert!(!dto.run_id.is_empty());

        // Bad mode is a PARSE request error.
        let e = svc
            .disassemble(DisassembleRequest {
                image_id: image_id.clone(),
                mode: "sideways".into(),
                thumb: false,
            })
            .expect_err("bad mode");
        assert_eq!(e.code.as_str(), "PARSE");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn workspace_layout_roundtrip_and_caps() {
        let dir = temp_dir("layout");
        let mut small = Config::default();
        small.limits.max_ipc_payload_bytes = 64;
        let mut svc = AppServices::with_config(small);

        // No project open: typed NOT_FOUND, not a panic.
        let e = svc.workspace_layout().expect_err("no project");
        assert_eq!(e.code.as_str(), "NOT_FOUND");

        svc.create_project(CreateProjectRequest {
            dir: dir.to_string_lossy().into_owned(),
            name: "layout-demo".into(),
        })
        .expect("create");
        assert_eq!(svc.workspace_layout().expect("get none"), None);

        svc.set_workspace_layout(SetWorkspaceLayoutRequest {
            layout_json: r#"{"theme":"dark","density":"compact"}"#.into(),
        })
        .expect("set layout");
        assert_eq!(
            svc.workspace_layout().expect("get layout").as_deref(),
            Some(r#"{"theme":"dark","density":"compact"}"#)
        );

        // Non-object JSON is rejected.
        let e = svc
            .set_workspace_layout(SetWorkspaceLayoutRequest {
                layout_json: "[1,2]".into(),
            })
            .expect_err("array layout");
        assert_eq!(e.code.as_str(), "PARSE");

        // Invalid JSON is rejected.
        let e = svc
            .set_workspace_layout(SetWorkspaceLayoutRequest {
                layout_json: "{nope".into(),
            })
            .expect_err("broken json");
        assert_eq!(e.code.as_str(), "PARSE");

        // Over the IPC cap: LIMIT_EXCEEDED, no silent truncation, old value kept.
        let big = format!(r#"{{"pad":"{}"}}"#, "x".repeat(200));
        let e = svc
            .set_workspace_layout(SetWorkspaceLayoutRequest { layout_json: big })
            .expect_err("oversized layout");
        assert_eq!(e.code.as_str(), "LIMIT_EXCEEDED");
        assert_eq!(
            svc.workspace_layout().expect("still old").as_deref(),
            Some(r#"{"theme":"dark","density":"compact"}"#)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn release_status_without_evidence_is_unavailable_not_passed() {
        let svc = AppServices::new();
        let status = svc.release_status();
        assert_eq!(status.promotion_status, "unavailable");
        assert_eq!(status.channel, "unassigned");
        assert_eq!(status.artifact_count, 0);
        assert!(!status.gates.is_empty());
        assert!(status
            .gates
            .iter()
            .all(|gate| gate.status == "unavailable" && gate.mandatory));
        assert!(status.disclosure.contains("not a release assertion"));
    }

    #[test]
    fn onboarding_status_reports_real_project_state() {
        let dir = temp_dir("onboarding");
        let mut svc = AppServices::new();
        let before = svc.onboarding_status();
        assert!(!before.project_open);
        assert_eq!(before.ai_provider_state, "not_assessed");
        assert_eq!(before.sample_project_state, "unavailable");
        assert!(before.next_step.contains("Create or open"));

        svc.create_project(CreateProjectRequest {
            dir: dir.to_string_lossy().into_owned(),
            name: "onboarding-demo".into(),
        })
        .expect("create");
        let after = svc.onboarding_status();
        assert!(after.project_open);
        assert_eq!(after.project_name.as_deref(), Some("onboarding-demo"));
        assert_eq!(after.schema_version, Some(3));
        assert!(after.next_step.contains("Import"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn case_bundle_preview_requires_project_and_redacts_entries() {
        let dir = temp_dir("casepreview");
        let mut svc = AppServices::new();
        let request = CaseBundlePreviewRequest {
            case_id: "case-alpha".into(),
            notebook_revision: 4,
            entries: vec![
                EvidenceEntryDto {
                    id: "zeta".into(),
                    claim: "token SECRET_VALUE".into(),
                    confidence: "high".into(),
                    provenance: EvidenceProvenanceDto {
                        source: "binary-loader".into(),
                        locator: "rva:0x401000".into(),
                    },
                },
                EvidenceEntryDto {
                    id: "alpha".into(),
                    claim: "entry point observed".into(),
                    confidence: "medium".into(),
                    provenance: EvidenceProvenanceDto {
                        source: "loader".into(),
                        locator: "entry".into(),
                    },
                },
            ],
            redaction_tokens: vec!["SECRET_VALUE".into()],
        };
        let err = svc.case_bundle_preview(&request).expect_err("needs project");
        assert_eq!(err.code.as_str(), "NOT_FOUND");

        svc.create_project(CreateProjectRequest {
            dir: dir.to_string_lossy().into_owned(),
            name: "case-demo".into(),
        })
        .expect("create");
        let preview = svc.case_bundle_preview(&request).expect("preview");
        assert!(preview.export_ready);
        assert!(!preview.persisted);
        assert_eq!(preview.entry_count, 2);
        assert_eq!(preview.entries[0].id, "alpha");
        assert!(!preview.entries[1].claim.contains("SECRET_VALUE"));
        assert_eq!(preview.integrity.len(), 64);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn case_bundle_save_and_load_roundtrip_under_project_exports() {
        let dir = temp_dir("casesave");
        let mut svc = AppServices::new();
        let request = CaseBundlePreviewRequest {
            case_id: "case-alpha".into(),
            notebook_revision: 2,
            entries: vec![EvidenceEntryDto {
                id: "entry-point".into(),
                claim: "entry point observed".into(),
                confidence: "high".into(),
                provenance: EvidenceProvenanceDto {
                    source: "binary-loader".into(),
                    locator: "rva:0x401000".into(),
                },
            }],
            redaction_tokens: vec![],
        };
        let err = svc.save_case_bundle(&request).expect_err("needs project");
        assert_eq!(err.code.as_str(), "NOT_FOUND");

        svc.create_project(CreateProjectRequest {
            dir: dir.to_string_lossy().into_owned(),
            name: "case-save-demo".into(),
        })
        .expect("create");

        let saved = svc.save_case_bundle(&request).expect("save");
        assert!(saved.persisted);
        assert!(saved.export_ready);
        let path = dir.join("exports").join("cases").join("case-alpha.json");
        assert!(path.is_file(), "saved bundle missing at {path:?}");

        let loaded = svc.load_case_bundle("case-alpha").expect("load");
        assert!(loaded.persisted);
        assert_eq!(loaded.integrity, saved.integrity);
        assert_eq!(loaded.entries.len(), 1);
        assert_eq!(loaded.entries[0].id, "entry-point");

        let traversal = svc.load_case_bundle("../escape").expect_err("traversal");
        assert_eq!(traversal.code.as_str(), "PARSE");
        let bad_save = svc
            .save_case_bundle(&CaseBundlePreviewRequest {
                case_id: "../escape".into(),
                ..request
            })
            .expect_err("bad case id");
        assert_eq!(bad_save.code.as_str(), "PARSE");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn request_validation_and_errors() {
        let mut svc = AppServices::new();
        let e = svc
            .create_project(CreateProjectRequest {
                dir: "  ".into(),
                name: "x".into(),
            })
            .expect_err("empty dir");
        assert_eq!(e.code.as_str(), "PARSE");
        let e2 = svc
            .open_project(OpenProjectRequest {
                dir: "/definitely/not/a/ravel/project".into(),
            })
            .expect_err("missing project");
        assert_eq!(e2.code.as_str(), "NOT_FOUND");
        assert!(!e2.retryable);
    }
}
