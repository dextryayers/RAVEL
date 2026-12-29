/**
 * Project/connection view store (PLAN §15): holds only view state —
 * connection status, last ping/project DTOs, layout cache, last error.
 * Domain state lives in Rust (`app-services`/`project-store`); this store
 * never invents project data, it mirrors real command results.
 */

import type {
  ApiError,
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
   * error attached — never a fake "connected".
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
      this.emit({ status: "connected", project, layoutJson: null, lastError: null });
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
      this.emit({ status: "connected", project, layoutJson: null, lastError: null });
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
      this.emit({ project: null, layoutJson: null, lastError: null });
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
