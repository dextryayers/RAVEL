/**
 * Wire DTOs mirrored from Rust `shared-types` / `app-services`
 * (PLAN ADR-0012, Appendix B.4/G.1). Every payload crossing IPC is treated
 * as untrusted `unknown` and narrowed through the guards in this module -
 * components never see raw invoke results.
 */

export type WireCode =
  | "PARSE"
  | "LIMIT_EXCEEDED"
  | "NOT_FOUND"
  | "CONFLICT"
  | "UNSUPPORTED"
  | "CANCELLED"
  | "TIMEOUT"
  | "PERMISSION_DENIED"
  | "BACKEND_ERROR"
  | "STORE_ERROR"
  | "INTERNAL"
  | "BAD_CURSOR";

const WIRE_CODES: ReadonlySet<string> = new Set([
  "PARSE",
  "LIMIT_EXCEEDED",
  "NOT_FOUND",
  "CONFLICT",
  "UNSUPPORTED",
  "CANCELLED",
  "TIMEOUT",
  "PERMISSION_DENIED",
  "BACKEND_ERROR",
  "STORE_ERROR",
  "INTERNAL",
  "BAD_CURSOR",
]);

/** Client-facing error DTO (Rust `ApiError`, App. B.4). */
export interface ApiError {
  code: WireCode;
  message: string;
  retryable: boolean;
  hint?: string;
}

/** JSON-RPC request accepted by the embedded MCP command. */
export interface McpJsonRpcRequest {
  jsonrpc: "2.0";
  id?: string | number | null;
  method: string;
  params?: unknown;
}

/** JSON-RPC response returned by the embedded MCP command. */
export interface McpJsonRpcResponse {
  jsonrpc: "2.0";
  id?: string | number | null;
  result?: unknown;
  error?: {
    code: number;
    message: string;
    data?: unknown;
  };
}

export function isMcpJsonRpcResponse(
  value: unknown,
): value is McpJsonRpcResponse | null {
  return (
    value === null ||
    (isRecord(value) &&
      value["jsonrpc"] === "2.0" &&
      (value["id"] === undefined ||
        value["id"] === null ||
        typeof value["id"] === "string" ||
        typeof value["id"] === "number") &&
      (value["result"] === undefined ||
        value["error"] === undefined ||
        isRecord(value["error"])))
  );
}

/** Provider-neutral evidence context prepared by the Rust investigator. */
export interface InvestigationDto {
  kind: string;
  image_id: string;
  context: {
    items: unknown[];
    byte_budget: number;
    truncated: boolean;
    rendered: string;
  };
  limitations: string[];
  question: string;
}

export function isInvestigationDto(value: unknown): value is InvestigationDto {
  return (
    isRecord(value) &&
    typeof value["kind"] === "string" &&
    typeof value["image_id"] === "string" &&
    isRecord(value["context"]) &&
    Array.isArray(value["context"]["items"]) &&
    typeof value["context"]["byte_budget"] === "number" &&
    typeof value["context"]["truncated"] === "boolean" &&
    typeof value["context"]["rendered"] === "string" &&
    isStringArray(value["limitations"]) &&
    typeof value["question"] === "string"
  );
}

/** Response to the `ping` command. */
export interface PingResponse {
  api_version: number;
  app_version: string;
  schema_version?: number;
  project_open: boolean;
}

/** Project DTO returned by create/open/current commands. */
export interface ProjectDto {
  id: string;
  name: string;
  created_at_ms: number;
  schema_version: number;
  integrity_ok: boolean;
  dir: string;
}

/** One imported image (import-command response row). */
export interface ImportedImageDto {
  id: string;
  sha256: string;
  source_path: string;
  size_bytes: number;
  format: string;
  arch?: string;
  entry_rva?: string;
  sections_count: number;
  symbols_count: number;
  strings_count: number;
  relocation_count: number;
  notes: string[];
}

/** Compact image row for project image lists. */
export interface ImageSummaryDto {
  id: string;
  sha256: string;
  source_path: string;
  size_bytes: number;
  format: string;
  arch?: string;
  entry_rva?: string;
  preferred_base: string;
  sections_count: number;
  symbols_count: number;
  strings_count: number;
}

/** Section/segment row for the metadata inspector. */
export interface SectionDto {
  name: string;
  rva: string;
  vsize: number;
  file_off: number;
  file_size: number;
  perms: number;
  kind: string;
  executable: boolean;
}

/** Symbol row for the metadata inspector. */
export interface SymbolDto {
  name: string;
  demangled?: string;
  rva?: string;
  kind: string;
  binding: string;
  confidence: string;
  rationale: string;
}

/** Extracted string row. */
export interface StringDto {
  rva: string;
  len: number;
  encoding: string;
  text: string;
  entropy: number;
}

/** Bounded image detail with mandatory truncation flags. */
/** Region classification over the section map (PLAN-2 P2-01). */
export interface RegionDto {
  start_rva: string;
  end_rva: string;
  kind: string;
  source: string;
}

export interface ImageDetailDto {
  image: ImageSummaryDto;
  sections: SectionDto[];
  symbols: SymbolDto[];
  symbols_total: number;
  symbols_truncated: boolean;
  strings: StringDto[];
  strings_total: number;
  strings_truncated: boolean;
  regions: RegionDto[];
}

function isStringArray(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((v) => typeof v === "string");
}

export function isImportedImageDto(value: unknown): value is ImportedImageDto {
  return (
    isRecord(value) &&
    typeof value["id"] === "string" &&
    typeof value["sha256"] === "string" &&
    typeof value["source_path"] === "string" &&
    typeof value["size_bytes"] === "number" &&
    typeof value["format"] === "string" &&
    isOptionalString(value["arch"]) &&
    isOptionalString(value["entry_rva"]) &&
    typeof value["sections_count"] === "number" &&
    typeof value["symbols_count"] === "number" &&
    typeof value["strings_count"] === "number" &&
    typeof value["relocation_count"] === "number" &&
    isStringArray(value["notes"])
  );
}

export function isImportedImageList(
  value: unknown,
): value is ImportedImageDto[] {
  return Array.isArray(value) && value.every(isImportedImageDto);
}

export function isImageSummaryDto(value: unknown): value is ImageSummaryDto {
  return (
    isRecord(value) &&
    typeof value["id"] === "string" &&
    typeof value["sha256"] === "string" &&
    typeof value["source_path"] === "string" &&
    typeof value["size_bytes"] === "number" &&
    typeof value["format"] === "string" &&
    isOptionalString(value["arch"]) &&
    isOptionalString(value["entry_rva"]) &&
    typeof value["preferred_base"] === "string" &&
    typeof value["sections_count"] === "number" &&
    typeof value["symbols_count"] === "number" &&
    typeof value["strings_count"] === "number"
  );
}

export function isImageSummaryList(
  value: unknown,
): value is ImageSummaryDto[] {
  return Array.isArray(value) && value.every(isImageSummaryDto);
}

export function isSectionDto(value: unknown): value is SectionDto {
  return (
    isRecord(value) &&
    typeof value["name"] === "string" &&
    typeof value["rva"] === "string" &&
    typeof value["vsize"] === "number" &&
    typeof value["file_off"] === "number" &&
    typeof value["file_size"] === "number" &&
    typeof value["perms"] === "number" &&
    typeof value["kind"] === "string" &&
    typeof value["executable"] === "boolean"
  );
}

export function isSymbolDto(value: unknown): value is SymbolDto {
  return (
    isRecord(value) &&
    typeof value["name"] === "string" &&
    isOptionalString(value["demangled"]) &&
    isOptionalString(value["rva"]) &&
    typeof value["kind"] === "string" &&
    typeof value["binding"] === "string" &&
    typeof value["confidence"] === "string" &&
    typeof value["rationale"] === "string"
  );
}

export function isStringDto(value: unknown): value is StringDto {
  return (
    isRecord(value) &&
    typeof value["rva"] === "string" &&
    typeof value["len"] === "number" &&
    typeof value["encoding"] === "string" &&
    typeof value["text"] === "string" &&
    typeof value["entropy"] === "number"
  );
}

export function isRegionDto(value: unknown): value is RegionDto {
  return (
    isRecord(value) &&
    typeof value["start_rva"] === "string" &&
    typeof value["end_rva"] === "string" &&
    typeof value["kind"] === "string" &&
    typeof value["source"] === "string"
  );
}

export function isImageDetailDto(value: unknown): value is ImageDetailDto {
  return (
    isRecord(value) &&
    isImageSummaryDto(value["image"]) &&
    Array.isArray(value["sections"]) &&
    value["sections"].every(isSectionDto) &&
    Array.isArray(value["symbols"]) &&
    value["symbols"].every(isSymbolDto) &&
    typeof value["symbols_total"] === "number" &&
    typeof value["symbols_truncated"] === "boolean" &&
    Array.isArray(value["strings"]) &&
    value["strings"].every(isStringDto) &&
    typeof value["strings_total"] === "number" &&
    typeof value["strings_truncated"] === "boolean" &&
    Array.isArray(value["regions"]) &&
    (value["regions"] as unknown[]).every(isRegionDto)
  );
}

/** One normalised instruction row. */
export interface InstructionDto {
  rva: string;
  size: number;
  mnemonic: string;
  operands: string[];
  flow: string;
  branch_target?: string;
  confidence: string;
  rationale: string;
}

/** One basic-block row. */
export interface BlockDto {
  start_rva: string;
  end_rva: string;
  successors: string[];
}

/** One scored function candidate. */
export interface FunctionCandidateDto {
  entry_rva: string;
  end_rva?: string;
  name?: string;
  confidence: string;
  rationale: string;
}

/** Disassembly response with truncation honesty flags. */
export interface DisassemblyDto {
  image_id: string;
  run_id: string;
  mode: string;
  instruction_total: number;
  instructions_truncated: boolean;
  instructions: InstructionDto[];
  block_total: number;
  blocks_truncated: boolean;
  blocks: BlockDto[];
  candidates: FunctionCandidateDto[];
  unresolved_indirect_count: number;
  truncated: boolean;
}

export function isInstructionDto(value: unknown): value is InstructionDto {
  return (
    isRecord(value) &&
    typeof value["rva"] === "string" &&
    typeof value["size"] === "number" &&
    typeof value["mnemonic"] === "string" &&
    isStringArray(value["operands"]) &&
    typeof value["flow"] === "string" &&
    isOptionalString(value["branch_target"]) &&
    typeof value["confidence"] === "string" &&
    typeof value["rationale"] === "string"
  );
}

export function isBlockDto(value: unknown): value is BlockDto {
  return (
    isRecord(value) &&
    typeof value["start_rva"] === "string" &&
    typeof value["end_rva"] === "string" &&
    isStringArray(value["successors"])
  );
}

export function isFunctionCandidateDto(
  value: unknown,
): value is FunctionCandidateDto {
  return (
    isRecord(value) &&
    typeof value["entry_rva"] === "string" &&
    isOptionalString(value["end_rva"]) &&
    isOptionalString(value["name"]) &&
    typeof value["confidence"] === "string" &&
    typeof value["rationale"] === "string"
  );
}

export function isDisassemblyDto(value: unknown): value is DisassemblyDto {
  return (
    isRecord(value) &&
    typeof value["image_id"] === "string" &&
    typeof value["run_id"] === "string" &&
    typeof value["mode"] === "string" &&
    typeof value["instruction_total"] === "number" &&
    typeof value["instructions_truncated"] === "boolean" &&
    Array.isArray(value["instructions"]) &&
    value["instructions"].every(isInstructionDto) &&
    typeof value["block_total"] === "number" &&
    typeof value["blocks_truncated"] === "boolean" &&
    Array.isArray(value["blocks"]) &&
    value["blocks"].every(isBlockDto) &&
    Array.isArray(value["candidates"]) &&
    value["candidates"].every(isFunctionCandidateDto) &&
    typeof value["unresolved_indirect_count"] === "number" &&
    typeof value["truncated"] === "boolean"
  );
}

/** One release gate in a backend evidence snapshot. */
export interface ReleaseGateDto {
  id: string;
  mandatory: boolean;
  status: string;
  evidence: string[];
  waiver_present: boolean;
}

/** Release evidence snapshot; unavailable states are explicit, never passed. */
export interface ReleaseStatusDto {
  api_version: number;
  app_version: string;
  channel: string;
  promotion_status: string;
  artifact_count: number;
  gates: ReleaseGateDto[];
  disclosure: string;
}

/** First-run capability snapshot returned by the Rust service. */
export interface OnboardingStatusDto {
  backend_state: string;
  app_version: string;
  api_version: number;
  schema_version?: number;
  project_open: boolean;
  project_name?: string;
  ai_provider_state: string;
  sample_project_state: string;
  next_step: string;
}

/** Provenance for one analyst evidence entry. */
export interface EvidenceProvenanceDto {
  source: string;
  locator: string;
}

/** One evidence entry in a case-bundle preview. */
export interface EvidenceEntryDto {
  id: string;
  claim: string;
  confidence: string;
  provenance: EvidenceProvenanceDto;
}

/** In-memory case export preview request. */
export interface CaseBundlePreviewRequest {
  case_id: string;
  notebook_revision: number;
  entries: EvidenceEntryDto[];
  redaction_tokens: string[];
}

/** Deterministic preview result; `persisted` is false for previews. */
export interface CaseBundlePreviewDto {
  case_id: string;
  schema_revision: number;
  notebook_revision: number;
  entries: EvidenceEntryDto[];
  entry_count: number;
  integrity: string;
  export_ready: boolean;
  persisted: boolean;
  disclosure: string;
}

export function isReleaseGateDto(value: unknown): value is ReleaseGateDto {
  return (
    isRecord(value) &&
    typeof value["id"] === "string" &&
    typeof value["mandatory"] === "boolean" &&
    typeof value["status"] === "string" &&
    isStringArray(value["evidence"]) &&
    typeof value["waiver_present"] === "boolean"
  );
}

export function isReleaseStatusDto(value: unknown): value is ReleaseStatusDto {
  return (
    isRecord(value) &&
    typeof value["api_version"] === "number" &&
    typeof value["app_version"] === "string" &&
    typeof value["channel"] === "string" &&
    typeof value["promotion_status"] === "string" &&
    typeof value["artifact_count"] === "number" &&
    Array.isArray(value["gates"]) &&
    value["gates"].every(isReleaseGateDto) &&
    typeof value["disclosure"] === "string"
  );
}

export function isOnboardingStatusDto(
  value: unknown,
): value is OnboardingStatusDto {
  return (
    isRecord(value) &&
    typeof value["backend_state"] === "string" &&
    typeof value["app_version"] === "string" &&
    typeof value["api_version"] === "number" &&
    isOptionalNumber(value["schema_version"]) &&
    typeof value["project_open"] === "boolean" &&
    isOptionalString(value["project_name"]) &&
    typeof value["ai_provider_state"] === "string" &&
    typeof value["sample_project_state"] === "string" &&
    typeof value["next_step"] === "string"
  );
}

export function isEvidenceProvenanceDto(
  value: unknown,
): value is EvidenceProvenanceDto {
  return (
    isRecord(value) &&
    typeof value["source"] === "string" &&
    typeof value["locator"] === "string"
  );
}

export function isEvidenceEntryDto(value: unknown): value is EvidenceEntryDto {
  return (
    isRecord(value) &&
    typeof value["id"] === "string" &&
    typeof value["claim"] === "string" &&
    typeof value["confidence"] === "string" &&
    isEvidenceProvenanceDto(value["provenance"])
  );
}

export function isCaseBundlePreviewDto(
  value: unknown,
): value is CaseBundlePreviewDto {
  return (
    isRecord(value) &&
    typeof value["case_id"] === "string" &&
    typeof value["schema_revision"] === "number" &&
    typeof value["notebook_revision"] === "number" &&
    Array.isArray(value["entries"]) &&
    value["entries"].every(isEvidenceEntryDto) &&
    typeof value["entry_count"] === "number" &&
    typeof value["integrity"] === "string" &&
    typeof value["export_ready"] === "boolean" &&
    typeof value["persisted"] === "boolean" &&
    typeof value["disclosure"] === "string"
  );
}

/** Bounded byte-window request for the hex viewer. */
export interface ImageBytesWindowRequest {
  image_id: string;
  rva: string;
  length: number;
}

/** Bounded byte window with file offset + truncation honesty. */
export interface ImageBytesWindowDto {
  image_id: string;
  rva: string;
  offset: number;
  bytes: number[];
  total_bytes: number;
  truncated: boolean;
}

export function isImageBytesWindowDto(
  value: unknown,
): value is ImageBytesWindowDto {
  return (
    isRecord(value) &&
    typeof value["image_id"] === "string" &&
    typeof value["rva"] === "string" &&
    typeof value["offset"] === "number" &&
    Array.isArray(value["bytes"]) &&
    value["bytes"].every(
      (byte) =>
        typeof byte === "number" &&
        Number.isInteger(byte) &&
        byte >= 0 &&
        byte <= 255,
    ) &&
    typeof value["total_bytes"] === "number" &&
    typeof value["truncated"] === "boolean"
  );
}

/** One evidence-backed indicator (never a verdict). */
export interface IndicatorDto {
  id: string;
  kind: string;
  label: string;
  observation: string;
  confidence: string;
  evidence: Array<{ evidence_id: string; locator: string; rationale: string }>;
  requires_analyst_review: boolean;
}

/** Bounded static intelligence report for one image. */
export interface IntelligenceReportDto {
  image_id: string;
  indicators: IndicatorDto[];
  limitations: string[];
  disclosure: string;
}

export function isIndicatorDto(value: unknown): value is IndicatorDto {
  return (
    isRecord(value) &&
    typeof value["id"] === "string" &&
    typeof value["kind"] === "string" &&
    typeof value["label"] === "string" &&
    typeof value["observation"] === "string" &&
    typeof value["confidence"] === "string" &&
    Array.isArray(value["evidence"]) &&
    value["evidence"].every(
      (item) =>
        isRecord(item) &&
        typeof item["evidence_id"] === "string" &&
        typeof item["locator"] === "string" &&
        typeof item["rationale"] === "string",
    ) &&
    typeof value["requires_analyst_review"] === "boolean"
  );
}

export function isIntelligenceReportDto(
  value: unknown,
): value is IntelligenceReportDto {
  return (
    isRecord(value) &&
    typeof value["image_id"] === "string" &&
    Array.isArray(value["indicators"]) &&
    value["indicators"].every(isIndicatorDto) &&
    isStringArray(value["limitations"]) &&
    typeof value["disclosure"] === "string"
  );
}

/** One structural function comparison row. */
export interface FunctionDiffDto {
  left_function_id: string | null;
  right_function_id: string | null;
  left_entry_rva: string | null;
  right_entry_rva: string | null;
  kind: string;
  similarity: string;
  changes: string[];
}

/** Structural diff report between two image snapshots. */
export interface DiffReportDto {
  left_image_id: string;
  right_image_id: string;
  functions: FunctionDiffDto[];
  truncated: boolean;
  algorithm: string;
}

export function isFunctionDiffDto(value: unknown): value is FunctionDiffDto {
  const optionalString = (item: unknown): boolean =>
    item === null || typeof item === "string";
  return (
    isRecord(value) &&
    optionalString(value["left_function_id"]) &&
    optionalString(value["right_function_id"]) &&
    optionalString(value["left_entry_rva"]) &&
    optionalString(value["right_entry_rva"]) &&
    typeof value["kind"] === "string" &&
    typeof value["similarity"] === "string" &&
    isStringArray(value["changes"])
  );
}

export function isDiffReportDto(value: unknown): value is DiffReportDto {
  return (
    isRecord(value) &&
    typeof value["left_image_id"] === "string" &&
    typeof value["right_image_id"] === "string" &&
    Array.isArray(value["functions"]) &&
    value["functions"].every(isFunctionDiffDto) &&
    typeof value["truncated"] === "boolean" &&
    typeof value["algorithm"] === "string"
  );
}

/** Native pseudocode result with provenance and source map. */
export interface PseudocodeDto {
  entry_rva: string;
  text: string;
  provenance: Record<string, unknown>;
  source_map: Array<Record<string, unknown>>;
  experimental: boolean;
  variables: Array<Record<string, unknown>>;
  types: Array<Record<string, unknown>>;
  diagnostics: string[];
}

export function isPseudocodeDto(value: unknown): value is PseudocodeDto {
  return (
    isRecord(value) &&
    typeof value["entry_rva"] === "string" &&
    typeof value["text"] === "string" &&
    isRecord(value["provenance"]) &&
    Array.isArray(value["source_map"]) &&
    value["source_map"].every(
      (item) => isRecord(item) && typeof item["line"] === "number",
    ) &&
    typeof value["experimental"] === "boolean" &&
    Array.isArray(value["variables"]) &&
    (value["variables"] as unknown[]).every(isRecord) &&
    Array.isArray(value["types"]) &&
    (value["types"] as unknown[]).every(isRecord) &&
    isStringArray(value["diagnostics"])
  );
}

export interface ConvertedCodeDto {
  entry_rva: string;
  language: string;
  code: string;
  experimental: boolean;
  types_count: number;
  variables_count: number;
}

export function isConvertedCodeDto(value: unknown): value is ConvertedCodeDto {
  return (
    isRecord(value) &&
    typeof value["entry_rva"] === "string" &&
    typeof value["language"] === "string" &&
    typeof value["code"] === "string" &&
    typeof value["experimental"] === "boolean" &&
    typeof value["types_count"] === "number" &&
    typeof value["variables_count"] === "number"
  );
}

export interface ConvertedProgramDto {
  language: string;
  code: string;
  functions: string[];
  deduplicated: number;
  remaining: number;
  experimental: boolean;
}

export function isConvertedProgramDto(value: unknown): value is ConvertedProgramDto {
  return (
    isRecord(value) &&
    typeof value["language"] === "string" &&
    typeof value["code"] === "string" &&
    Array.isArray(value["functions"]) &&
    (value["functions"] as unknown[]).every((item) => typeof item === "string") &&
    typeof value["deduplicated"] === "number" &&
    typeof value["remaining"] === "number" &&
    typeof value["experimental"] === "boolean"
  );
}

export interface XrefDto {
  from_rva: string;
  to_rva: string | null;
  kind: string;
  confidence: string;
  rationale: string;
}

export interface XrefListDto {
  target_rva: string;
  xrefs: XrefDto[];
  total: number;
  truncated: boolean;
}

export interface AnnotationDto {
  rva: string;
  kind: string;
  body: string;
  actor: string;
  created_at_ms: number;
}

export interface CallGraphNodeDto {
  entry_rva: string;
  name: string | null;
  level: number | null;
}

export interface CallGraphEdgeDto {
  from_rva: string;
  to_rva: string;
  kind: string;
}

export interface CallGraphDto {
  nodes: CallGraphNodeDto[];
  edges: CallGraphEdgeDto[];
  unresolved_indirect_count: number;
  truncated: boolean;
}

export function isXrefDto(value: unknown): value is XrefDto {
  return (
    isRecord(value) &&
    typeof value["from_rva"] === "string" &&
    (value["to_rva"] === null || typeof value["to_rva"] === "string") &&
    typeof value["kind"] === "string" &&
    typeof value["confidence"] === "string" &&
    typeof value["rationale"] === "string"
  );
}

export function isXrefListDto(value: unknown): value is XrefListDto {
  return (
    isRecord(value) &&
    typeof value["target_rva"] === "string" &&
    Array.isArray(value["xrefs"]) &&
    (value["xrefs"] as unknown[]).every(isXrefDto) &&
    typeof value["total"] === "number" &&
    typeof value["truncated"] === "boolean"
  );
}

export function isAnnotationDto(value: unknown): value is AnnotationDto {
  return (
    isRecord(value) &&
    typeof value["rva"] === "string" &&
    typeof value["kind"] === "string" &&
    typeof value["body"] === "string" &&
    typeof value["actor"] === "string" &&
    typeof value["created_at_ms"] === "number"
  );
}

export function isAnnotationList(value: unknown): value is AnnotationDto[] {
  return Array.isArray(value) && value.every(isAnnotationDto);
}

export function isFunctionCandidateList(
  value: unknown,
): value is FunctionCandidateDto[] {
  return Array.isArray(value) && value.every(isFunctionCandidateDto);
}

export function isCallGraphDto(value: unknown): value is CallGraphDto {
  return (
    isRecord(value) &&
    Array.isArray(value["nodes"]) &&
    (value["nodes"] as unknown[]).every(
      (node) =>
        isRecord(node) &&
        typeof node["entry_rva"] === "string" &&
        (node["name"] === null || typeof node["name"] === "string") &&
        (node["level"] === null || typeof node["level"] === "number"),
    ) &&
    Array.isArray(value["edges"]) &&
    (value["edges"] as unknown[]).every(
      (edge) =>
        isRecord(edge) &&
        typeof edge["from_rva"] === "string" &&
        typeof edge["to_rva"] === "string" &&
        typeof edge["kind"] === "string",
    ) &&
    typeof value["unresolved_indirect_count"] === "number" &&
    typeof value["truncated"] === "boolean"
  );
}

export interface JobDto {
  job_id: string;
  status: string;
  percent: number;
  message: string;
  image_id: string;
  mode: string;
}

export function isJobDto(value: unknown): value is JobDto {
  return (
    isRecord(value) &&
    typeof value["job_id"] === "string" &&
    typeof value["status"] === "string" &&
    typeof value["percent"] === "number" &&
    typeof value["message"] === "string" &&
    typeof value["image_id"] === "string" &&
    typeof value["mode"] === "string"
  );
}

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isWireCode(value: unknown): value is WireCode {
  return typeof value === "string" && WIRE_CODES.has(value);
}

function isOptionalString(value: unknown): boolean {
  return value === undefined || typeof value === "string";
}

function isOptionalNumber(value: unknown): boolean {
  return value === undefined || typeof value === "number";
}

export function isApiError(value: unknown): value is ApiError {
  return (
    isRecord(value) &&
    isWireCode(value["code"]) &&
    typeof value["message"] === "string" &&
    typeof value["retryable"] === "boolean" &&
    isOptionalString(value["hint"])
  );
}

export function isPingResponse(value: unknown): value is PingResponse {
  return (
    isRecord(value) &&
    typeof value["api_version"] === "number" &&
    typeof value["app_version"] === "string" &&
    typeof value["project_open"] === "boolean" &&
    isOptionalNumber(value["schema_version"])
  );
}

export function isProjectDto(value: unknown): value is ProjectDto {
  return (
    isRecord(value) &&
    typeof value["id"] === "string" &&
    typeof value["name"] === "string" &&
    typeof value["created_at_ms"] === "number" &&
    typeof value["schema_version"] === "number" &&
    typeof value["integrity_ok"] === "boolean" &&
    typeof value["dir"] === "string"
  );
}

/**
 * Normalise any invoke rejection into an `ApiError`. Tauri serialises the
 * Rust `ApiError` verbatim on the error path; anything else (JS errors,
 * unexpected shapes) becomes a typed INTERNAL error - never a raw throw
 * into the UI tree.
 */
export function toApiError(value: unknown): ApiError {
  if (isApiError(value)) {
    return value;
  }
  if (value instanceof Error) {
    return {
      code: "INTERNAL",
      message: value.message,
      retryable: false,
      hint: "Export diagnostics from Settings before reporting this bug.",
    };
  }
  return {
    code: "INTERNAL",
    message: "Unexpected backend response",
    retryable: false,
    hint: "Export diagnostics from Settings before reporting this bug.",
  };
}
