/**
 * Wire DTOs mirrored from Rust `shared-types` / `app-services`
 * (PLAN ADR-0012, Appendix B.4/G.1). Every payload crossing IPC is treated
 * as untrusted `unknown` and narrowed through the guards in this module —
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
export interface ImageDetailDto {
  image: ImageSummaryDto;
  sections: SectionDto[];
  symbols: SymbolDto[];
  symbols_total: number;
  symbols_truncated: boolean;
  strings: StringDto[];
  strings_total: number;
  strings_truncated: boolean;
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
    typeof value["strings_truncated"] === "boolean"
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
 * unexpected shapes) becomes a typed INTERNAL error — never a raw throw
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
