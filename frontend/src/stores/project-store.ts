/**
 * Project/connection view store (PLAN §15): holds only view state -
 * connection status, last ping/project DTOs, layout cache, last error.
 * Domain state lives in Rust (`app-services`/`project-store`); this store
 * never invents project data, it mirrors real command results.
 */

import type {
  ApiError,
  DisassemblyDto,
  ImageDetailDto,
  ImageSummaryDto,
  ImportedImageDto,
  PingResponse,
  ProjectDto,
} from "../contracts/dto.js";
import { IpcError, ipc } from "../services/ipc-client.js";

export type ConnectionStatus =
  | "disconnected"
  | "connecting"
  | "connected"
  | "error";

export interface ProjectState {
  status: ConnectionStatus;
  ping: PingResponse | null;
  project: ProjectDto | null;
  layoutJson: string | null;
  lastError: ApiError | null;
  /** Imported images in the open project; null = not loaded / no project. */
  images: ImageSummaryDto[] | null;
  /** Currently inspected image id, if any. */
  selectedImageId: string | null;
  /** Bounded detail for the selected image, when loaded. */
  imageDetail: ImageDetailDto | null;
  /** Latest disassembly result for the selected image, when run. */
  disassembly: DisassemblyDto | null;
  /** Whether a disassembly run is in flight. */
  disassembling: boolean;
}

export type ActionResult<T> =
  | { ok: true; value: T }
  | { ok: false; error: ApiError };

type Listener = (state: ProjectState) => void;

const INITIAL: ProjectState = {
  status: "disconnected",
  ping: null,
  project: null,
  layoutJson: null,
  lastError: null,
  images: null,
  selectedImageId: null,
  imageDetail: null,
  disassembly: null,
  disassembling: false,
};

function toActionError(error: unknown): ApiError {
  if (error instanceof IpcError) {
    return error.api;
  }
  return {
    code: "INTERNAL",
    message: error instanceof Error ? error.message : "Unexpected error",
    retryable: false,
  };
}

export class ProjectStore {
  private state: ProjectState = { ...INITIAL };
  private readonly listeners = new Set<Listener>();

  /** Subscribe to state changes; returns the unsubscribe function. */
  subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  getState(): ProjectState {
    return this.state;
  }

  private emit(patch: Partial<ProjectState>): void {
    this.state = { ...this.state, ...patch };
    for (const listener of this.listeners) {
      listener(this.state);
    }
  }

  /**
   * Connect: ping the backend, then adopt the currently open project (if
   * any). Failure leaves an honest disconnected/error state with the typed
   * error attached - never a fake "connected".
   */
  async connect(): Promise<ActionResult<PingResponse>> {
    this.emit({ status: "connecting", lastError: null });
    try {
      const ping = await ipc.ping();
      let project: ProjectDto | null = null;
      if (ping.project_open) {
        project = await ipc.currentProject();
      }
      this.emit({ status: "connected", ping, project, lastError: null });
      if (project !== null) {
        await this.refreshImages();
      }
      return { ok: true, value: ping };
    } catch (error) {
      const apiError = toActionError(error);
      this.emit({
        status: "error",
        ping: null,
        project: null,
        lastError: apiError,
      });
      return { ok: false, error: apiError };
    }
  }

  /** Create + open a new project; refreshes ping afterwards. */
  async create(dir: string, name: string): Promise<ActionResult<ProjectDto>> {
    try {
      const project = await ipc.createProject(dir, name);
      this.emit({
        status: "connected",
        project,
        layoutJson: null,
        lastError: null,
        images: [],
        selectedImageId: null,
        imageDetail: null,
      });
      await this.refreshPing();
      return { ok: true, value: project };
    } catch (error) {
      const apiError = toActionError(error);
      this.emit({ lastError: apiError });
      return { ok: false, error: apiError };
    }
  }

  /** Open an existing project directory. */
  async open(dir: string): Promise<ActionResult<ProjectDto>> {
    try {
      const project = await ipc.openProject(dir);
      this.emit({
        status: "connected",
        project,
        layoutJson: null,
        lastError: null,
        selectedImageId: null,
        imageDetail: null,
      });
      await this.refreshImages();
      await this.refreshPing();
      return { ok: true, value: project };
    } catch (error) {
      const apiError = toActionError(error);
      this.emit({ lastError: apiError });
      return { ok: false, error: apiError };
    }
  }

  /** Close the current project (if any). */
  async close(): Promise<ActionResult<boolean>> {
    try {
      const wasOpen = await ipc.closeProject();
      this.emit({
        project: null,
        layoutJson: null,
        lastError: null,
        images: null,
        selectedImageId: null,
        imageDetail: null,
        disassembly: null,
        disassembling: false,
      });
      await this.refreshPing();
      return { ok: true, value: wasOpen };
    } catch (error) {
      const apiError = toActionError(error);
      this.emit({ lastError: apiError });
      return { ok: false, error: apiError };
    }
  }

  /** Load the persisted workspace layout for the open project. */
  async loadLayout(): Promise<ActionResult<string | null>> {
    try {
      const layoutJson = await ipc.getWorkspaceLayout();
      this.emit({ layoutJson });
      return { ok: true, value: layoutJson };
    } catch (error) {
      const apiError = toActionError(error);
      this.emit({ lastError: apiError });
      return { ok: false, error: apiError };
    }
  }

  /** Persist workspace layout JSON (Rust validates + size-caps it). */
  async saveLayout(layoutJson: string): Promise<ActionResult<null>> {
    try {
      await ipc.setWorkspaceLayout(layoutJson);
      this.emit({ layoutJson, lastError: null });
      return { ok: true, value: null };
    } catch (error) {
      const apiError = toActionError(error);
      this.emit({ lastError: apiError });
      return { ok: false, error: apiError };
    }
  }

  /** Reload the image list for the open project. */
  async refreshImages(): Promise<ActionResult<ImageSummaryDto[]>> {
    try {
      const images = await ipc.listImages();
      this.emit({ images });
      return { ok: true, value: images };
    } catch (error) {
      const apiError = toActionError(error);
      this.emit({ lastError: apiError });
      return { ok: false, error: apiError };
    }
  }

  /**
   * Import a binary (never executed). On success the list refreshes and
   * the first imported image becomes the selection (detail loaded).
   */
  async importBinary(
    path: string,
    rawBase?: string,
    rawArch?: string,
  ): Promise<ActionResult<ImportedImageDto[]>> {
    try {
      const imported = await ipc.importBinary(path, rawBase, rawArch);
      await this.refreshImages();
      if (imported.length > 0) {
        await this.selectImage(imported[0]!.id);
      }
      return { ok: true, value: imported };
    } catch (error) {
      const apiError = toActionError(error);
      this.emit({ lastError: apiError });
      return { ok: false, error: apiError };
    }
  }

  /** Disassemble the selected image; results persist via the run id. */
  /** Apply a finished streaming-job DTO without re-running analysis. */
  applyDisassembly(dto: DisassemblyDto): void {
    this.emit({ disassembly: dto, disassembling: false, lastError: null });
  }

  async disassemble(
    mode: "recursive" | "linear",
    thumb: boolean,
  ): Promise<ActionResult<DisassemblyDto>> {
    const imageId = this.state.selectedImageId;
    if (imageId === null) {
      const error: ApiError = {
        code: "NOT_FOUND",
        message: "No image selected to disassemble.",
        retryable: false,
      };
      this.emit({ lastError: error });
      return { ok: false, error };
    }
    this.emit({ disassembling: true });
    try {
      const dto = await ipc.disassemble(imageId, mode, thumb);
      this.emit({ disassembly: dto, disassembling: false, lastError: null });
      return { ok: true, value: dto };
    } catch (error) {
      const apiError = toActionError(error);
      this.emit({ disassembling: false, lastError: apiError });
      return { ok: false, error: apiError };
    }
  }

  /** Select an image and load its bounded detail (null clears). */
  async selectImage(
    imageId: string | null,
  ): Promise<ActionResult<ImageDetailDto | null>> {
    if (imageId === null) {
      this.emit({ selectedImageId: null, imageDetail: null, disassembly: null });
      return { ok: true, value: null };
    }
    try {
      const detail = await ipc.imageDetail(imageId);
      this.emit({ selectedImageId: imageId, imageDetail: detail, disassembly: null });
      return { ok: true, value: detail };
    } catch (error) {
      const apiError = toActionError(error);
      this.emit({ lastError: apiError, selectedImageId: imageId, imageDetail: null, disassembly: null });
      return { ok: false, error: apiError };
    }
  }

  private async refreshPing(): Promise<void> {
    try {
      const ping = await ipc.ping();
      this.emit({ ping });
    } catch {
      // A failed refresh must not mask the completed action; the next
      // explicit connect() surfaces connectivity problems honestly.
    }
  }
}

/** Shared singleton (module store pattern, PLAN §15). */
export const projectStore = new ProjectStore();
