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
