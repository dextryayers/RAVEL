/**
 * UI view store (PLAN §15): theme, density, bottom-panel visibility, and the
 * bounded session log shown in the console panel. Theme/density are real
 * token swaps on <html> and are persisted into the project workspace layout
 * by the shell when a project is open.
 */

export type Theme = "dark" | "light";
export type Density = "comfortable" | "compact";
export type FontScale = "small" | "medium" | "large";
export type LogOutcome = "ok" | "error" | "info";

export interface LogLine {
  id: number;
  atMs: number;
  action: string;
  outcome: LogOutcome;
  detail: string;
}

export interface UiState {
  theme: Theme;
  density: Density;
  fontScale: FontScale;
  bottomOpen: boolean;
  logLines: readonly LogLine[];
}

type Listener = (state: UiState) => void;

/** Hard cap for the in-memory session log (bounded caches, PLAN §15). */
const MAX_LOG_LINES = 200;

function applyToDocument(theme: Theme, density: Density, fontScale: FontScale): void {
  if (typeof document !== "undefined") {
    document.documentElement.dataset["theme"] = theme;
    document.documentElement.dataset["density"] = density;
    document.documentElement.dataset["fontScale"] = fontScale;
  }
}

export class UiStore {
  private state: UiState = {
    theme: "dark",
    density: "comfortable",
    fontScale: "medium",
    bottomOpen: true,
    logLines: [],
  };
  private readonly listeners = new Set<Listener>();
  private nextLogId = 1;

  subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  getState(): UiState {
    return this.state;
  }

  private emit(patch: Partial<UiState>): void {
    this.state = { ...this.state, ...patch };
    for (const listener of this.listeners) {
      listener(this.state);
    }
  }

  /** Set theme and apply the token swap immediately. */
  setTheme(theme: Theme): void {
    applyToDocument(theme, this.state.density, this.state.fontScale);
    this.emit({ theme });
  }

  /** Set density (row-height token) and apply immediately. */
  setDensity(density: Density): void {
    applyToDocument(this.state.theme, density, this.state.fontScale);
    this.emit({ density });
  }

  /** Set the UI text scale without changing workspace density. */
  setFontScale(fontScale: FontScale): void {
    applyToDocument(this.state.theme, this.state.density, fontScale);
    this.emit({ fontScale });
  }

  toggleBottom(): void {
    this.emit({ bottomOpen: !this.state.bottomOpen });
  }

  setBottomOpen(open: boolean): void {
    this.emit({ bottomOpen: open });
  }

  /** Append one bounded session-log line (oldest lines roll off). */
  log(action: string, outcome: LogOutcome, detail: string): void {
    const line: LogLine = {
      id: this.nextLogId,
      atMs: Date.now(),
      action,
      outcome,
      detail,
    };
    this.nextLogId += 1;
    const lines = [...this.state.logLines, line].slice(-MAX_LOG_LINES);
    this.emit({ logLines: lines });
  }

  clearLog(): void {
    this.emit({ logLines: [] });
  }
}

/** Shared singleton (module store pattern, PLAN §15). */
export const uiStore = new UiStore();
