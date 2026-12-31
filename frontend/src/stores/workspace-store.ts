/**
 * Workspace interaction state for PHASE-06/07.
 *
 * This store owns view composition only. Binary facts remain in
 * `projectStore`; an empty/unavailable viewer is therefore a real state, not
 * a synthetic fixture.
 */

export type WorkspaceViewId =
  | "overview"
  | "assembly"
  | "pseudocode"
  | "hex"
  | "graph"
  | "ai"
  | "mcp"
  | "debugger"
  | "diff"
  | "intelligence"
  | "plugins"
  | "health"
  | "release"
  | "onboarding"
  | "evidence"
  | "settings";

export type RightPanelTab = "inspector" | "live" | "ai";

export interface WorkspaceTab {
  id: WorkspaceViewId;
  label: string;
  icon: string;
  closable: boolean;
}

export interface WorkspaceBookmark {
  rva: string;
  label: string;
}

export interface WorkspaceState {
  tabs: readonly WorkspaceTab[];
  activeView: WorkspaceViewId;
  explorerOpen: boolean;
  inspectorOpen: boolean;
  rightTab: RightPanelTab;
  consoleOpen: boolean;
  commandPaletteOpen: boolean;
  commandQuery: string;
  selectedRva: string | null;
  selectedBlock: string | null;
  navHistory: readonly string[];
  navIndex: number;
  bookmarks: readonly WorkspaceBookmark[];
  leftWidth: number;
  rightWidth: number;
  bottomHeight: number;
}

export interface WorkspaceLayout {
  activeView: WorkspaceViewId;
  explorerOpen: boolean;
  inspectorOpen: boolean;
  rightTab: RightPanelTab;
  consoleOpen: boolean;
  leftWidth: number;
  rightWidth: number;
  bottomHeight: number;
  bookmarks: readonly WorkspaceBookmark[];
}

type Listener = (state: WorkspaceState) => void;

const VIEW_META: Record<WorkspaceViewId, Omit<WorkspaceTab, "id">> = {
  overview: { label: "Overview", icon: "grid", closable: false },
  assembly: { label: "Assembly", icon: "code", closable: true },
  pseudocode: { label: "Pseudocode", icon: "braces", closable: true },
  hex: { label: "Hex", icon: "hex", closable: true },
  graph: { label: "Graph", icon: "graph", closable: true },
  ai: { label: "AI and MCP", icon: "spark", closable: true },
  mcp: { label: "MCP monitor", icon: "plug", closable: true },
  debugger: { label: "Debugger", icon: "debug", closable: true },
  diff: { label: "Binary diff", icon: "diff", closable: true },
  intelligence: { label: "Intelligence", icon: "shield", closable: true },
  plugins: { label: "Plugin manager", icon: "puzzle", closable: true },
  health: { label: "Engineering health", icon: "pulse", closable: true },
  release: { label: "Release center", icon: "seal", closable: true },
  onboarding: { label: "First run", icon: "compass", closable: true },
  evidence: { label: "Evidence cabinet", icon: "archive", closable: true },
  settings: { label: "Settings", icon: "gear", closable: true },
};

const INITIAL: WorkspaceState = {
  tabs: [{ id: "overview", ...VIEW_META.overview }],
  activeView: "overview",
  explorerOpen: true,
  inspectorOpen: true,
  rightTab: "inspector",
  consoleOpen: true,
  commandPaletteOpen: false,
  commandQuery: "",
  selectedRva: null,
  selectedBlock: null,
  navHistory: [],
  navIndex: -1,
  bookmarks: [],
  leftWidth: 288,
  rightWidth: 340,
  bottomHeight: 200,
};

function clamp(value: number, min: number, max: number): number {
  return Math.round(Math.max(min, Math.min(max, value)));
}

export class WorkspaceStore {
  private state: WorkspaceState = { ...INITIAL };
  private readonly listeners = new Set<Listener>();

  subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  getState(): WorkspaceState {
    return this.state;
  }

  /** Clear project-scoped view state before another project is loaded. */
  resetForProject(): void {
    this.emit({ ...INITIAL, tabs: [...INITIAL.tabs], bookmarks: [] });
  }

  private emit(patch: Partial<WorkspaceState>): void {
    this.state = { ...this.state, ...patch };
    for (const listener of this.listeners) {
      listener(this.state);
    }
  }

  openView(view: WorkspaceViewId): void {
    if (!this.state.tabs.some((tab) => tab.id === view)) {
      const tab = { id: view, ...VIEW_META[view] };
      this.emit({ tabs: [...this.state.tabs, tab], activeView: view });
      return;
    }
    this.emit({ activeView: view });
  }

  closeView(view: WorkspaceViewId): void {
    const tab = this.state.tabs.find((candidate) => candidate.id === view);
    if (tab === undefined || !tab.closable) {
      return;
    }
    const tabs = this.state.tabs.filter((candidate) => candidate.id !== view);
    const activeView =
      this.state.activeView === view
        ? (tabs[tabs.length - 1]?.id ?? "overview")
        : this.state.activeView;
    this.emit({ tabs, activeView });
  }

  setActiveView(view: WorkspaceViewId): void {
    this.openView(view);
  }

  setExplorerOpen(open: boolean): void {
    this.emit({ explorerOpen: open });
  }

  setInspectorOpen(open: boolean): void {
    this.emit({ inspectorOpen: open });
  }

  /** Select a right-panel tab and make sure the panel is visible. */
  setRightTab(rightTab: RightPanelTab): void {
    this.emit({ rightTab, inspectorOpen: true });
  }

  setConsoleOpen(open: boolean): void {
    this.emit({ consoleOpen: open });
  }

  setCommandPaletteOpen(open: boolean): void {
    this.emit({ commandPaletteOpen: open, commandQuery: open ? this.state.commandQuery : "" });
  }

  setCommandQuery(commandQuery: string): void {
    this.emit({ commandQuery });
  }

  selectAddress(rva: string | null, block: string | null = null): void {
    if (rva === null) {
      this.emit({ selectedRva: null, selectedBlock: block });
      return;
    }
    const current =
      this.state.navIndex >= 0 ? this.state.navHistory[this.state.navIndex] : undefined;
    if (current === rva) {
      this.emit({ selectedRva: rva, selectedBlock: block });
      return;
    }
    const trimmed = this.state.navHistory.slice(0, this.state.navIndex + 1);
    trimmed.push(rva);
    const capped = trimmed.slice(-100);
    this.emit({
      selectedRva: rva,
      selectedBlock: block,
      navHistory: capped,
      navIndex: capped.length - 1,
    });
  }

  canGoBack(): boolean {
    return this.state.navIndex > 0;
  }

  canGoForward(): boolean {
    return (
      this.state.navIndex >= 0 &&
      this.state.navIndex < this.state.navHistory.length - 1
    );
  }

  goBack(): void {
    if (!this.canGoBack()) return;
    const navIndex = this.state.navIndex - 1;
    this.emit({
      selectedRva: this.state.navHistory[navIndex] ?? null,
      selectedBlock: null,
      navIndex,
    });
  }

  goForward(): void {
    if (!this.canGoForward()) return;
    const navIndex = this.state.navIndex + 1;
    this.emit({
      selectedRva: this.state.navHistory[navIndex] ?? null,
      selectedBlock: null,
      navIndex,
    });
  }

  toggleBookmark(rva: string, label = "Analyst bookmark"): void {
    const existing = this.state.bookmarks.some((bookmark) => bookmark.rva === rva);
    const bookmarks = existing
      ? this.state.bookmarks.filter((bookmark) => bookmark.rva !== rva)
      : [...this.state.bookmarks, { rva, label }];
    this.emit({ bookmarks });
  }

  isBookmarked(rva: string): boolean {
    return this.state.bookmarks.some((bookmark) => bookmark.rva === rva);
  }

  setPanelWidths(leftWidth: number, rightWidth: number): void {
    this.emit({
      leftWidth: clamp(leftWidth, 200, 520),
      rightWidth: clamp(rightWidth, 260, 560),
    });
  }

  setBottomHeight(bottomHeight: number): void {
    this.emit({ bottomHeight: clamp(bottomHeight, 110, 520) });
  }

  toLayout(): WorkspaceLayout {
    const {
      activeView,
      explorerOpen,
      inspectorOpen,
      rightTab,
      consoleOpen,
      leftWidth,
      rightWidth,
      bottomHeight,
      bookmarks,
    } =
      this.state;
    return {
      activeView,
      explorerOpen,
      inspectorOpen,
      rightTab,
      consoleOpen,
      leftWidth,
      rightWidth,
      bottomHeight,
      bookmarks,
    };
  }

  applyLayout(value: unknown): boolean {
    if (typeof value !== "object" || value === null || Array.isArray(value)) {
      return false;
    }
    const record = value as Record<string, unknown>;
    const activeView = record["activeView"];
    const validView =
      typeof activeView === "string" && activeView in VIEW_META
        ? (activeView as WorkspaceViewId)
        : "overview";
    const bool = (key: string, fallback: boolean): boolean =>
      typeof record[key] === "boolean" ? record[key] as boolean : fallback;
    const number = (key: string, fallback: number): number =>
      typeof record[key] === "number" && Number.isFinite(record[key])
        ? record[key] as number
        : fallback;
    const bookmarks = Array.isArray(record["bookmarks"])
      ? record["bookmarks"].filter((bookmark): bookmark is Record<string, unknown> =>
      typeof bookmark === "object" && bookmark !== null && !Array.isArray(bookmark),
        ).flatMap((bookmark) => {
          const rva = bookmark["rva"];
          const label = bookmark["label"];
          return typeof rva === "string" && typeof label === "string"
            ? [{ rva, label }]
            : [];
        })
      : [];
    const rightTabValue = record["rightTab"];
    const rightTab: RightPanelTab =
      rightTabValue === "live" || rightTabValue === "ai"
        ? rightTabValue
        : "inspector";
    this.emit({
      activeView: validView,
      explorerOpen: bool("explorerOpen", this.state.explorerOpen),
      inspectorOpen: bool("inspectorOpen", this.state.inspectorOpen),
      rightTab,
      consoleOpen: bool("consoleOpen", this.state.consoleOpen),
      leftWidth: clamp(number("leftWidth", this.state.leftWidth), 200, 520),
      rightWidth: clamp(number("rightWidth", this.state.rightWidth), 260, 560),
      bottomHeight: clamp(number("bottomHeight", this.state.bottomHeight), 110, 520),
      bookmarks,
    });
    this.openView(validView);
    return true;
  }
}

export const workspaceStore = new WorkspaceStore();
