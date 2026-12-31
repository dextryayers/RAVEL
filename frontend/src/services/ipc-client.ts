/**
 * Single typed IPC client (PLAN §15/§16): wraps every Tauri command,
 * runtime-validates responses through `contracts/dto` guards, normalises
 * errors to `ApiError`, and applies the interactive 30 s timeout
 * (App. G.1). No component may call Tauri `invoke` directly.
 */

import { invoke } from "@tauri-apps/api/core";
import {
  isCaseBundlePreviewDto,
  isDiffReportDto,
  isDisassemblyDto,
  isIntelligenceReportDto,
  isImageDetailDto,
  isImageBytesWindowDto,
  isImageSummaryList,
  isImportedImageList,
  isInvestigationDto,
  isMcpJsonRpcResponse,
  isOnboardingStatusDto,
  isPingResponse,
  isPseudocodeDto,
  isConvertedCodeDto,
  isConvertedProgramDto,
  isXrefListDto,
  isAnnotationDto,
  isAnnotationList,
  isFunctionCandidateList,
  isCallGraphDto,
  isJobDto,
  isProjectDto,
  isReleaseStatusDto,
  toApiError,
  type ApiError,
  type CaseBundlePreviewDto,
  type CaseBundlePreviewRequest,
  type DiffReportDto,
  type DisassemblyDto,
  type IntelligenceReportDto,
  type ImageDetailDto,
  type ImageBytesWindowDto,
  type ImageBytesWindowRequest,
  type ImageSummaryDto,
  type ImportedImageDto,
  type InvestigationDto,
  type McpJsonRpcRequest,
  type McpJsonRpcResponse,
  type OnboardingStatusDto,
  type PingResponse,
  type ProjectDto,
  type PseudocodeDto,
  type FunctionCandidateDto,
  type XrefListDto,
  type AnnotationDto,
  type CallGraphDto,
  type JobDto,
  type ConvertedCodeDto,
  type ConvertedProgramDto,
  type ReleaseStatusDto,
} from "../contracts/dto.js";

/** Typed error thrown by every `IpcClient` method. */
export class IpcError extends Error {
  readonly api: ApiError;

  constructor(api: ApiError) {
    super(api.message);
    this.name = "IpcError";
    this.api = api;
  }
}

type Guard<T> = (value: unknown) => value is T;

const INTERACTIVE_TIMEOUT_MS = 30_000;

function isBoolean(value: unknown): value is boolean {
  return typeof value === "boolean";
}

function isStringOrNull(value: unknown): value is string | null {
  return value === null || typeof value === "string";
}

function timeoutError(command: string): IpcError {
  return new IpcError({
    code: "TIMEOUT",
    message: `${command} did not respond within ${INTERACTIVE_TIMEOUT_MS / 1000}s`,
    retryable: true,
    hint: "Retry, or narrow the scope (single function instead of whole binary).",
  });
}

export class IpcClient {
  /** True only inside the Tauri WebView (`__TAURI_INTERNALS__` present). */
  readonly isTauri: boolean;

  constructor() {
    this.isTauri =
      typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  }

  private async call<T>(
    command: string,
    args: Record<string, unknown> | undefined,
    guard: Guard<T>,
  ): Promise<T> {
    if (!this.isTauri) {
      throw new IpcError({
        code: "UNSUPPORTED",
        message:
          "RAVEL backend is unreachable in a plain browser (this preview has no Rust core).",
        retryable: false,
        hint: "Open the RAVEL desktop app, or run the Tauri shell in dev mode.",
      });
    }
    let timer: number | undefined;
    const timeout = new Promise<never>((_resolve, reject) => {
      timer = window.setTimeout(
        () => reject(timeoutError(command)),
        INTERACTIVE_TIMEOUT_MS,
      );
    });
    let raw: unknown;
    try {
      const invocation =
        args === undefined ? invoke(command) : invoke(command, args);
      raw = await Promise.race([invocation, timeout]);
    } catch (error) {
      if (error instanceof IpcError) {
        throw error;
      }
      throw new IpcError(toApiError(error));
    } finally {
      if (timer !== undefined) {
        window.clearTimeout(timer);
      }
    }
    if (!guard(raw)) {
      throw new IpcError({
        code: "INTERNAL",
        message: `Invalid ${command} response payload (contract drift?)`,
        retryable: false,
        hint: "Export diagnostics from Settings before reporting this bug.",
      });
    }
    return raw;
  }

  /** Liveness + version probe (works with no project open). */
  ping(): Promise<PingResponse> {
    return this.call("ping", undefined, isPingResponse);
  }

  /** Create and open a new project in `dir`. */
  createProject(dir: string, name: string): Promise<ProjectDto> {
    return this.call(
      "create_project",
      { request: { dir, name } },
      isProjectDto,
    );
  }

  /** Open an existing project directory. */
  openProject(dir: string): Promise<ProjectDto> {
    return this.call("open_project", { request: { dir } }, isProjectDto);
  }

  /** Current project DTO (NOT_FOUND when none is open). */
  currentProject(): Promise<ProjectDto> {
    return this.call("current_project", undefined, isProjectDto);
  }

  /** Close the current project. Resolves whether one was open. */
  closeProject(): Promise<boolean> {
    return this.call("close_project", undefined, isBoolean);
  }

  /** Stored workspace layout JSON, if any. */
  getWorkspaceLayout(): Promise<string | null> {
    // Rust `Option<String>` serialises as string|null once normalised by
    // the caller through isStringOrNull below.
    return this.call("get_workspace_layout", undefined, isStringOrNull);
  }

  /** Persist workspace layout JSON (Rust validates + caps size). */
  async setWorkspaceLayout(layoutJson: string): Promise<void> {
    await this.call(
      "set_workspace_layout",
      { request: { layout_json: layoutJson } },
      isAnyPayload,
    );
  }

  /** Native folder picker; null when the analyst cancels. */
  pickProjectDir(): Promise<string | null> {
    return this.call("pick_project_dir", undefined, isStringOrNull);
  }

  /** Import a binary file into the open project (never executed). */
  importBinary(
    path: string,
    rawBase?: string,
    rawArch?: string,
  ): Promise<ImportedImageDto[]> {
    const request: Record<string, unknown> = { path };
    if (rawBase !== undefined && rawBase.trim() !== "") {
      request["raw_base"] = rawBase.trim();
    }
    if (rawArch !== undefined && rawArch.trim() !== "") {
      request["raw_arch"] = rawArch.trim();
    }
    return this.call("import_binary", { request }, isImportedImageList);
  }

  /** Image summaries for the open project. */
  listImages(): Promise<ImageSummaryDto[]> {
    return this.call("list_images", undefined, isImageSummaryList);
  }

  /** Bounded detail (sections + first pages) for one image. */
  imageDetail(imageId: string): Promise<ImageDetailDto> {
    return this.call("image_detail", { imageId }, isImageDetailDto);
  }

  /** Native file picker for binary import; null on cancel. */
  pickBinaryFile(): Promise<string | null> {
    return this.call("pick_binary_file", undefined, isStringOrNull);
  }

  /** Disassemble one image (`recursive` primary, `linear` available). */
  disassemble(
    imageId: string,
    mode: "recursive" | "linear",
    thumb: boolean,
  ): Promise<DisassemblyDto> {
    return this.call(
      "disassemble",
      { request: { image_id: imageId, mode, thumb } },
      isDisassemblyDto,
    );
  }

  /** Dispatch one embedded MCP JSON-RPC request through the Tauri shell. */
  mcpDispatch(
    request: McpJsonRpcRequest,
  ): Promise<McpJsonRpcResponse | null> {
    return this.call(
      "mcp_dispatch",
      { request },
      isMcpJsonRpcResponse,
    );
  }

  /** Release evidence snapshot; unavailable gates remain unavailable. */
  releaseStatus(): Promise<ReleaseStatusDto> {
    return this.call("release_status", undefined, isReleaseStatusDto);
  }

  /** First-run capability snapshot from the Rust service. */
  onboardingStatus(): Promise<OnboardingStatusDto> {
    return this.call("onboarding_status", undefined, isOnboardingStatusDto);
  }

  /** Validate/order/redact a case preview in memory; nothing is persisted. */
  caseBundlePreview(
    request: CaseBundlePreviewRequest,
  ): Promise<CaseBundlePreviewDto> {
    return this.call(
      "case_bundle_preview",
      { request },
      isCaseBundlePreviewDto,
    );
  }

  /** Save a verified case bundle under the open project's exports/cases/. */
  saveCaseBundle(
    request: CaseBundlePreviewRequest,
  ): Promise<CaseBundlePreviewDto> {
    return this.call(
      "save_case_bundle",
      { request },
      isCaseBundlePreviewDto,
    );
  }

  /** Load and integrity-verify a saved case bundle by case id. */
  loadCaseBundle(caseId: string): Promise<CaseBundlePreviewDto> {
    return this.call(
      "load_case_bundle",
      { caseId },
      isCaseBundlePreviewDto,
    );
  }

  /** Bounded byte window by RVA for the hex viewer (never whole-file). */
  imageBytesWindow(
    request: ImageBytesWindowRequest,
  ): Promise<ImageBytesWindowDto> {
    return this.call(
      "image_bytes_window",
      { request },
      isImageBytesWindowDto,
    );
  }

  /** Bounded static intelligence scan over one image's real facts. */
  imageIntelligence(imageId: string): Promise<IntelligenceReportDto> {
    return this.call("image_intelligence", { imageId }, isIntelligenceReportDto);
  }

  /** Structural diff between two images' candidate functions. */
  imageDiff(leftImageId: string, rightImageId: string): Promise<DiffReportDto> {
    return this.call(
      "image_diff",
      { leftImageId, rightImageId },
      isDiffReportDto,
    );
  }

  /** Experimental native pseudocode for one known function candidate. */
  imagePseudocode(imageId: string, entryRva: string): Promise<PseudocodeDto> {
    return this.call(
      "image_pseudocode",
      { imageId, entryRva },
      isPseudocodeDto,
    );
  }

  /** Convert one known function candidate to a target language (experimental). */
  convertPseudocode(
    imageId: string,
    entryRva: string,
    language: string,
  ): Promise<ConvertedCodeDto> {
    return this.call(
      "convert_pseudocode",
      { imageId, entryRva, language },
      isConvertedCodeDto,
    );
  }

  /** Convert all known function candidates up to a cap (experimental). */
  convertAllCode(
    imageId: string,
    language: string,
    maxFunctions = 64,
  ): Promise<ConvertedProgramDto> {
    return this.call(
      "convert_all_code",
      { imageId, language, maxFunctions },
      isConvertedProgramDto,
    );
  }

  /** Stored function candidates for one image (PLAN-2 P2-02). */
  imageFunctions(imageId: string): Promise<FunctionCandidateDto[]> {
    return this.call("image_functions", { imageId }, isFunctionCandidateList);
  }

  /** Cross-references pointing at one target RVA (bounded page). */
  imageXrefs(imageId: string, targetRva: string): Promise<XrefListDto> {
    return this.call("image_xrefs", { imageId, targetRva }, isXrefListDto);
  }

  /** Analyst annotations for one image, optionally filtered by RVA. */
  imageAnnotations(
    imageId: string,
    rva: string | null,
  ): Promise<AnnotationDto[]> {
    return this.call("image_annotations", { imageId, rva }, isAnnotationList);
  }

  /** Persist one analyst annotation (comment, note, or bookmark). */
  addAnnotation(
    imageId: string,
    rva: string,
    kind: string,
    body: string,
  ): Promise<AnnotationDto> {
    return this.call(
      "add_annotation",
      { imageId, rva, kind, body },
      isAnnotationDto,
    );
  }

  /** Call graph over stored function candidates with BFS levels. */
  imageCallGraph(imageId: string): Promise<CallGraphDto> {
    return this.call("image_call_graph", { imageId }, isCallGraphDto);
  }

  /** Start a streaming disassembly job on a worker thread (PLAN-2 P2-06). */
  startDisassemblyJob(imageId: string, mode: string): Promise<string> {
    return this.call("start_disassembly_job", { imageId, mode }, (value): value is string => typeof value === "string");
  }

  /** Snapshot of one disassembly job. */
  disassemblyJobStatus(jobId: string): Promise<JobDto> {
    return this.call("disassembly_job_status", { jobId }, isJobDto);
  }

  /** Request cancellation of a running disassembly job. */
  cancelDisassemblyJob(jobId: string): Promise<boolean> {
    return this.call("cancel_disassembly_job", { jobId }, (value): value is boolean => typeof value === "boolean");
  }

  /** Finished disassembly DTO for one job, when available. */
  disassemblyJobResult(jobId: string): Promise<DisassemblyDto | null> {
    return this.call(
      "disassembly_job_result",
      { jobId },
      (value): value is DisassemblyDto | null => value === null || isDisassemblyDto(value),
    );
  }

  /** Prepare bounded evidence context without invoking an AI provider. */
  aiPrepareBinary(imageId: string, question: string): Promise<InvestigationDto> {
    return this.call(
      "ai_prepare_binary",
      { imageId, question },
      isInvestigationDto,
    );
  }
}

// Void commands return no meaningful payload (null/undefined), so there is
// nothing to narrow - errors still surface through the rejection path.
function isAnyPayload(_value: unknown): _value is unknown {
  return true;
}

/** Shared singleton used by all stores/components. */
export const ipc = new IpcClient();
