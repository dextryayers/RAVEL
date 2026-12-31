/**
 * `ravel-app` - application shell frame (PLAN §15/§33, App. I.2).
 *
 * Owns the fixed PHASE-01 layout (topbar / project / centre / settings /
 * console) that PHASE-06 replaces with Dockview behind this same host
 * interface. Responsibilities here:
 *  - mirror store state into the topbar/panels,
 *  - apply the persisted workspace layout when a project opens and save
 *    theme/density/bottom-panel changes back (debounced, real IPC),
 *  - keyboard shortcuts that are actually implemented (App. I.3 subset):
 *    Ctrl/Cmd+Shift+O focus open-project, "?" help, Esc closes help.
 * Corrupt stored layout degrades to defaults with a log line (§31) -
 * analyst data in the DB is never touched by layout handling.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { join } from "lit/directives/join.js";
import { customElement, state } from "lit/decorators.js";
import { isRecord } from "../contracts/dto.js";
import "../panels/centre-panel.js";
import "../panels/console-panel.js";
import "../panels/project-panel.js";
import type { RavelProjectPanel } from "../panels/project-panel.js";
import "../panels/onboarding-panel.js";
import type { RavelOnboardingPanel } from "../panels/onboarding-panel.js";
import "../panels/settings-panel.js";
import {
  projectStore,
  type ProjectState,
} from "../stores/project-store.js";
import {
  uiStore,
  type Density,
  type FontScale,
  type Theme,
  type UiState,
} from "../stores/ui-store.js";
import {
  workspaceStore,
  type WorkspaceState,
} from "../stores/workspace-store.js";
import "./command-palette.js";
import "./topbar.js";
import "./workspace-view.js";

const LAYOUT_SAVE_DEBOUNCE_MS = 400;

function svgIcon(paths: string): TemplateResult {
  return html`<svg
    width="18"
    height="18"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.7"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    focusable="false"
    .innerHTML=${paths}
  ></svg>`;
}

const ICON_FOLDER = svgIcon(
  '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
);
const ICON_CODE = svgIcon(
  '<path d="M8 8 3.5 12 8 16"/><path d="m16 8 4.5 4L16 16"/><path d="M13.5 5l-3 14"/>',
);
const ICON_BRACES = svgIcon(
  '<path d="M8.5 4.5c-1.8 0-2.5 1-2.5 2.5v3c0 1-.4 1.8-1.2 2 .8.2 1.2 1 1.2 2v3c0 1.5.7 2.5 2.5 2.5M15.5 4.5c1.8 0 2.5 1 2.5 2.5v3c0 1 .4 1.8 1.2 2-.8.2-1.2 1-1.2 2v3c0 1.5-.7 2.5-2.5 2.5"/>',
);
const ICON_GRAPH = svgIcon(
  '<circle cx="6" cy="6" r="2.5"/><circle cx="18" cy="8" r="2.5"/><circle cx="9" cy="18" r="2.5"/><path d="M8.2 7.2 15.6 7.8M7 8.3l1.3 7M16.4 10.1 11.1 16.3"/>',
);
const ICON_TERMINAL = svgIcon(
  '<rect x="2.5" y="4" width="19" height="16" rx="3"/><path d="M6 9.5 9.5 12 6 14.5"/><path d="M11.5 14.8H17"/>',
);
const ICON_SLIDERS = svgIcon(
  '<path d="M4 6h9M17.5 6H20M4 12h3M11.5 12H20M4 18h11M19.5 18H20"/><circle cx="15" cy="6" r="2"/><circle cx="9.5" cy="12" r="2"/><circle cx="17.5" cy="18" r="2"/>',
);
const ICON_ARCHIVE = svgIcon(
  '<rect x="3.5" y="4" width="17" height="4.5" rx="1"/><path d="M5.5 8.5v9A1.5 1.5 0 0 0 7 19h10a1.5 1.5 0 0 0 1.5-1.5v-9"/><path d="M10 12.5h4"/>',
);
const ICON_SPARK = svgIcon(
  '<path d="M12 3.5 13.8 10l6.5 2-6.5 2L12 20.5 10.2 14l-6.5-2 6.5-2z"/>',
);
const ICON_SEAL = svgIcon(
  '<circle cx="12" cy="12" r="8.5"/><path d="m8.3 12.3 2.5 2.5 4.9-5.1"/>',
);
const ICON_GEAR = svgIcon(
  '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>',
);

interface FocusFormDetail {
  mode: "create" | "open";
}

function parseLayoutTheme(value: unknown): Theme | null {
  return value === "dark" || value === "light" ? value : null;
}

function parseLayoutDensity(value: unknown): Density | null {
  return value === "comfortable" || value === "compact" ? value : null;
}

function parseLayoutFontScale(value: unknown): FontScale | null {
  return value === "small" || value === "medium" || value === "large"
    ? value
    : null;
}

const SHORTCUT_ROWS: ReadonlyArray<{ keys: string[]; label: string }> = [
  { keys: ["Ctrl/Cmd+K"], label: "Open the command palette" },
  { keys: ["Ctrl/Cmd+1-4"], label: "Open assembly, pseudocode, hex, or graph" },
  { keys: ["Ctrl/Cmd+G"], label: "Go to an RVA (hex) and open it in Assembly" },
  { keys: ["Alt+Left", "Alt+Right"], label: "Back or forward in selection history" },
  { keys: ["Ctrl/Cmd+J"], label: "Toggle the console panel" },
  { keys: ["Ctrl/Cmd+B"], label: "Toggle the explorer panel" },
  { keys: ["Ctrl/Cmd+Alt+B"], label: "Toggle the inspector panel" },
  { keys: ["Ctrl/Cmd+Alt+I"], label: "Open the Inspector right panel tab" },
  { keys: ["Ctrl/Cmd+Alt+L"], label: "Open the Live Code right panel tab" },
  { keys: ["Ctrl/Cmd+Alt+A"], label: "Open the AI and MCP right panel tab" },
  { keys: ["Ctrl/Cmd+Shift+O"], label: "Focus the launch page Open-project field (or binary import while a project is open)" },
  { keys: ["Arrows on a focused divider"], label: "Resize the adjacent panel. Double-click a divider to reset it." },
  { keys: ["?"], label: "Open this help" },
  { keys: ["Esc"], label: "Close this dialog (focus returns to the invoker)" },
  { keys: ["Tab", "Shift+Tab"], label: "Move through controls (visible focus ring)" },
];

@customElement("ravel-app")
export class RavelApp extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private uiState: UiState = uiStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  @state() private gotoText = "";

  private unsubscribes: Array<() => void> = [];
  private layoutSaveTimer: number | undefined;
  private suppressLayoutSave = false;
  private appliedLayoutForProjectId: string | null = null;

  static override styles = css`
    @keyframes panel-in {
      from {
        opacity: 0;
        transform: translateY(4px);
      }
      to {
        opacity: 1;
        transform: translateY(0);
      }
    }
    @keyframes dialog-in {
      from {
        opacity: 0;
        transform: translateY(6px);
      }
      to {
        opacity: 1;
        transform: translateY(0);
      }
    }
    :host {
      display: flex;
      flex-direction: column;
      height: 100%;
      background: var(--bg-0);
      color: var(--text-1);
      font-family: var(--font-ui);
      font-size: var(--fs-ui);
      line-height: var(--lh-ui);
    }
    .main {
      display: flex;
      flex: 1;
      min-height: 0;
    }
    .launch {
      display: flex;
      flex: 1;
      min-height: 0;
      animation: panel-in var(--dur-slow) var(--ease-out) both;
    }
    .launch > * {
      flex: 1;
      min-width: 0;
    }
    .hidden-mode {
      display: none !important;
    }
    .rail {
      width: var(--rail-w);
      flex: none;
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 6px;
      padding: 10px 7px;
      background: var(--bg-1);
      border-right: 1px solid var(--border);
    }
    .rail-btn {
      display: inline-grid;
      place-items: center;
      width: 42px;
      height: 42px;
      padding: 0;
      border: 1px solid transparent;
      border-radius: 11px;
      background: transparent;
      color: var(--text-2);
      cursor: pointer;
      transition:
        transform var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        color var(--dur-fast) var(--ease-out);
    }
    .rail-btn:hover {
      transform: translateX(2px);
      background: var(--bg-2);
      color: var(--text-1);
    }
    .rail-btn:active { transform: translateX(0); }
    .rail-btn[aria-pressed="true"],
    .rail-btn.active-view {
      background: var(--accent-wash);
      border-color: var(--accent-dim);
      box-shadow: inset 3px 0 0 var(--accent);
      color: var(--accent-strong);
    }
    .rail-btn .rail-hex {
      font: 700 11px var(--font-mono);
    }
    .rail-sep {
      width: 24px;
      height: 1px;
      margin: 4px 0;
      background: var(--border-strong);
    }
    .rail-spacer {
      flex: 1;
    }
    .splitter-v,
    .splitter-h {
      position: relative;
      flex: none;
      touch-action: none;
      z-index: 3;
    }
    .splitter-v {
      width: 11px;
      margin: 0 -5px;
      cursor: col-resize;
    }
    .splitter-h {
      height: 11px;
      margin: -5px 0;
      cursor: row-resize;
    }
    .splitter-v::after,
    .splitter-h::after {
      content: "";
      position: absolute;
      background: var(--border-strong);
      opacity: 0;
      transition:
        opacity var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out);
    }
    .splitter-v::after {
      top: 0;
      bottom: 0;
      left: 5px;
      width: 1px;
    }
    .splitter-h::after {
      left: 0;
      right: 0;
      top: 5px;
      height: 1px;
    }
    .splitter-v:hover::after,
    .splitter-h:hover::after,
    .splitter-v:active::after,
    .splitter-h:active::after,
    .splitter-v:focus-visible::after,
    .splitter-h:focus-visible::after {
      opacity: 1;
      background: var(--accent);
    }
    .splitter-v:focus-visible,
    .splitter-h:focus-visible {
      outline: none;
    }
    .left {
      width: var(--left-w);
      flex: none;
      border-right: 1px solid var(--border);
      background: var(--bg-1);
      min-height: 0;
      display: flex;
      animation: panel-in var(--dur-normal) var(--ease-out) both;
    }
    .left > * {
      flex: 1;
      min-width: 0;
    }
    .centre {
      flex: 1;
      min-width: 0;
      min-height: 0;
      display: flex;
    }
    .centre > * {
      flex: 1;
      min-width: 0;
    }
    .right {
      width: var(--right-w);
      flex: none;
      border-left: 1px solid var(--border);
      background: var(--bg-1);
      min-height: 0;
      display: flex;
      animation: panel-in var(--dur-normal) var(--ease-out) both;
    }
    .right > * {
      flex: 1;
      min-width: 0;
    }
    .bottom {
      height: var(--bottom-h);
      flex: none;
      display: flex;
      border-top: 1px solid var(--border);
      animation: panel-in var(--dur-normal) var(--ease-out) both;
    }
    .bottom > * {
      flex: 1;
      min-width: 0;
    }
    dialog {
      border: 1px solid var(--border-strong);
      border-radius: var(--r-dialog);
      box-shadow: var(--shadow-dialog);
      background: var(--bg-1);
      color: var(--text-1);
      padding: var(--sp-5);
      max-width: 460px;
      width: calc(100vw - 48px);
    }
    dialog[open] {
      animation: dialog-in var(--dur-normal) var(--ease-out) both;
    }
    dialog::backdrop {
      background: rgb(2 4 10 / 55%);
      backdrop-filter: blur(2px);
    }
    dialog h2 {
      margin: 0 0 var(--sp-3);
      font-size: var(--fs-ui);
    }
    dialog table {
      border-collapse: collapse;
      width: 100%;
      font-size: var(--fs-sm);
    }
    dialog td {
      padding: 4px 8px 4px 0;
      color: var(--text-2);
      vertical-align: top;
    }
    dialog td:first-child {
      white-space: nowrap;
      color: var(--text-1);
    }
    dialog kbd {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      border: 1px solid var(--border);
      border-bottom-width: 2px;
      border-radius: 3px;
      padding: 0 4px;
      background: var(--bg-2);
    }
    dialog button {
      margin-top: var(--sp-4);
      height: var(--control-h);
      padding: 0 var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      cursor: pointer;
    }
    dialog button:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    .goto-input {
      width: 100%;
      min-height: 34px;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      padding: 0 var(--sp-3);
      font-family: var(--font-mono);
      font-size: var(--fs-sm);
    }
    .goto-input:focus {
      border-color: var(--accent);
      outline: none;
      box-shadow: 0 0 0 3px var(--accent-wash);
    }
    .goto-actions {
      display: flex;
      gap: var(--sp-2);
      margin-top: var(--sp-3);
    }
  `;

  override connectedCallback(): void {
    super.connectedCallback();
    this.unsubscribes.push(
      projectStore.subscribe((s) => {
        this.projectState = s;
        this.onProjectStateChanged(s);
      }),
      uiStore.subscribe((s) => {
        this.uiState = s;
        if (workspaceStore.getState().consoleOpen !== s.bottomOpen) {
          workspaceStore.setConsoleOpen(s.bottomOpen);
        }
        this.scheduleLayoutSave();
      }),
      workspaceStore.subscribe((s) => {
        this.workspaceState = s;
        if (this.uiState.bottomOpen !== s.consoleOpen) {
          uiStore.setBottomOpen(s.consoleOpen);
        }
        this.scheduleLayoutSave();
      }),
    );
    window.addEventListener("keydown", this.onKeyDown);
    this.addEventListener("ravel:focus-project-form", this.onFocusProjectForm);
    this.addEventListener("ravel:help", this.onHelpEvent);
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    for (const u of this.unsubscribes) {
      u();
    }
    this.unsubscribes = [];
    window.removeEventListener("keydown", this.onKeyDown);
    this.removeEventListener("ravel:focus-project-form", this.onFocusProjectForm);
    this.removeEventListener("ravel:help", this.onHelpEvent);
    if (this.layoutSaveTimer !== undefined) {
      window.clearTimeout(this.layoutSaveTimer);
    }
  }

  private resizeDrag: {
    kind: "left" | "right" | "bottom";
    startX: number;
    startY: number;
    left: number;
    right: number;
    bottom: number;
  } | null = null;

  private beginResize(
    kind: "left" | "right" | "bottom",
    event: PointerEvent,
  ): void {
    const el = event.currentTarget as HTMLElement;
    el.setPointerCapture(event.pointerId);
    this.resizeDrag = {
      kind,
      startX: event.clientX,
      startY: event.clientY,
      left: this.workspaceState.leftWidth,
      right: this.workspaceState.rightWidth,
      bottom: this.workspaceState.bottomHeight,
    };
    event.preventDefault();
  }

  private onResizeMove = (event: PointerEvent): void => {
    const drag = this.resizeDrag;
    if (drag === null) return;
    const dx = event.clientX - drag.startX;
    const dy = event.clientY - drag.startY;
    if (drag.kind === "left") {
      workspaceStore.setPanelWidths(drag.left + dx, drag.right);
    } else if (drag.kind === "right") {
      workspaceStore.setPanelWidths(drag.left, drag.right - dx);
    } else {
      workspaceStore.setBottomHeight(drag.bottom - dy);
    }
  };

  private onResizeEnd = (event: PointerEvent): void => {
    const el = event.currentTarget as HTMLElement;
    try {
      el.releasePointerCapture(event.pointerId);
    } catch {
      // Capture may already be released; ending the drag is enough.
    }
    this.resizeDrag = null;
  };

  private onSplitterKey(
    kind: "left" | "right" | "bottom",
    event: KeyboardEvent,
  ): void {
    const step = event.shiftKey ? 24 : 8;
    const ws = this.workspaceState;
    let handled = true;
    if (kind === "left" && event.key === "ArrowRight") {
      workspaceStore.setPanelWidths(ws.leftWidth + step, ws.rightWidth);
    } else if (kind === "left" && event.key === "ArrowLeft") {
      workspaceStore.setPanelWidths(ws.leftWidth - step, ws.rightWidth);
    } else if (kind === "right" && event.key === "ArrowRight") {
      workspaceStore.setPanelWidths(ws.leftWidth, ws.rightWidth - step);
    } else if (kind === "right" && event.key === "ArrowLeft") {
      workspaceStore.setPanelWidths(ws.leftWidth, ws.rightWidth + step);
    } else if (kind === "bottom" && event.key === "ArrowUp") {
      workspaceStore.setBottomHeight(ws.bottomHeight + step);
    } else if (kind === "bottom" && event.key === "ArrowDown") {
      workspaceStore.setBottomHeight(ws.bottomHeight - step);
    } else {
      handled = false;
    }
    if (handled) event.preventDefault();
  }

  private resetSplitter(kind: "left" | "right" | "bottom"): void {
    const ws = this.workspaceState;
    if (kind === "left") {
      workspaceStore.setPanelWidths(288, ws.rightWidth);
    } else if (kind === "right") {
      workspaceStore.setPanelWidths(ws.leftWidth, 340);
    } else {
      workspaceStore.setBottomHeight(200);
    }
  }

  private toggleExplorer(): void {
    workspaceStore.setExplorerOpen(!this.workspaceState.explorerOpen);
  }

  private toggleInspector(): void {
    workspaceStore.setInspectorOpen(!this.workspaceState.inspectorOpen);
  }

  private toggleConsole(): void {
    workspaceStore.setConsoleOpen(!this.workspaceState.consoleOpen);
  }

  private onProjectStateChanged(s: ProjectState): void {
    const id = s.project?.id ?? null;
    if (id !== null && id !== this.appliedLayoutForProjectId) {
      workspaceStore.resetForProject();
      this.appliedLayoutForProjectId = id;
      void this.loadAndApplyLayout();
    }
    if (id === null) {
      if (this.appliedLayoutForProjectId !== null) {
        workspaceStore.resetForProject();
      }
      this.appliedLayoutForProjectId = null;
    }
  }

  private async loadAndApplyLayout(): Promise<void> {
    const result = await projectStore.loadLayout();
    if (!result.ok) {
      uiStore.log(
        "workspace.layout.load",
        "error",
        result.error.message,
      );
      return;
    }
    if (result.value === null) {
      uiStore.log("workspace.layout.load", "info", "no saved layout");
      return;
    }
    let parsed: unknown;
    try {
      parsed = JSON.parse(result.value) as unknown;
    } catch {
      uiStore.log(
        "workspace.layout.load",
        "error",
        "stored layout is not valid JSON: keeping defaults",
      );
      return;
    }
    if (!isRecord(parsed)) {
      uiStore.log(
        "workspace.layout.load",
        "error",
        "stored layout is not an object: keeping defaults",
      );
      return;
    }
    this.suppressLayoutSave = true;
    const theme = parseLayoutTheme(parsed["theme"]);
    if (theme !== null) {
      uiStore.setTheme(theme);
    }
    const density = parseLayoutDensity(parsed["density"]);
    if (density !== null) {
      uiStore.setDensity(density);
    }
    const fontScale = parseLayoutFontScale(parsed["fontScale"]);
    if (fontScale !== null) {
      uiStore.setFontScale(fontScale);
    }
    const bottomOpen = parsed["bottomOpen"];
    if (typeof bottomOpen === "boolean") {
      uiStore.setBottomOpen(bottomOpen);
    }
    const workspace = parsed["workspace"];
    if (workspace !== undefined) {
      workspaceStore.applyLayout(workspace);
    } else if (parsed["activeView"] !== undefined) {
      workspaceStore.applyLayout(parsed);
    }
    this.suppressLayoutSave = false;
    uiStore.log("workspace.layout.load", "ok", "applied saved layout");
  }

  private scheduleLayoutSave(): void {
    if (this.suppressLayoutSave || this.projectState.project === null) {
      return;
    }
    if (this.layoutSaveTimer !== undefined) {
      window.clearTimeout(this.layoutSaveTimer);
    }
    this.layoutSaveTimer = window.setTimeout(() => {
      this.layoutSaveTimer = undefined;
      void this.saveLayoutNow();
    }, LAYOUT_SAVE_DEBOUNCE_MS);
  }

  private async saveLayoutNow(): Promise<void> {
    const { theme, density, fontScale, bottomOpen } = this.uiState;
    const payload = JSON.stringify({
      theme,
      density,
      fontScale,
      bottomOpen,
      workspace: workspaceStore.toLayout(),
    });
    const result = await projectStore.saveLayout(payload);
    if (!result.ok) {
      uiStore.log(
        "workspace.layout.save",
        "error",
        result.error.message,
      );
    }
  }

  private projectPanel(): RavelProjectPanel | null {
    return this.renderRoot.querySelector<RavelProjectPanel>(
      "ravel-project-panel",
    );
  }

  private findOnboardingPanel(
    root: ParentNode,
    depth = 0,
  ): RavelOnboardingPanel | null {
    if (depth > 6) return null;
    const direct = root.querySelector<RavelOnboardingPanel>(
      "ravel-onboarding-panel",
    );
    if (direct !== null) return direct;
    for (const el of Array.from(root.querySelectorAll("*"))) {
      const shadow = (el as HTMLElement).shadowRoot;
      if (shadow !== null) {
        const hit = this.findOnboardingPanel(shadow, depth + 1);
        if (hit !== null) return hit;
      }
    }
    return null;
  }

  private onFocusProjectForm = (event: Event): void => {
    const detail = (event as CustomEvent<FocusFormDetail>).detail;
    if (this.projectState.project !== null) {
      this.projectPanel()?.focusImportPath();
      return;
    }
    workspaceStore.openView("onboarding");
    window.setTimeout(() => {
      const panel = this.findOnboardingPanel(this.renderRoot);
      if (detail?.mode === "create") {
        panel?.focusCreateDir();
      } else {
        panel?.focusOpenDir();
      }
    }, 0);
  };

  private onHelpEvent = (): void => {
    this.openHelp();
  };

  private onKeyDown = (event: KeyboardEvent): void => {
    const mod = event.ctrlKey || event.metaKey;
    if (mod && !event.shiftKey && !event.altKey) {
      const views = ["assembly", "pseudocode", "hex", "graph"] as const;
      const index = Number(event.key) - 1;
      const view = views[index];
      if (view !== undefined) {
        event.preventDefault();
        workspaceStore.openView(view);
        return;
      }
    }
    if (event.altKey && !mod) {
      const target = event.target as HTMLElement | null;
      const tag = target?.tagName ?? "";
      const inField =
        tag === "INPUT" || tag === "TEXTAREA" || target?.isContentEditable;
      if (!inField && event.key === "ArrowLeft") {
        event.preventDefault();
        workspaceStore.goBack();
        return;
      }
      if (!inField && event.key === "ArrowRight") {
        event.preventDefault();
        workspaceStore.goForward();
        return;
      }
    }
    if (mod && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "g") {
      event.preventDefault();
      this.openGoto();
      return;
    }
    if (mod && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "j") {
      event.preventDefault();
      workspaceStore.setConsoleOpen(!this.workspaceState.consoleOpen);
      return;
    }
    if (mod && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "b") {
      event.preventDefault();
      workspaceStore.setExplorerOpen(!this.workspaceState.explorerOpen);
      return;
    }
    if (mod && event.altKey && event.key.toLowerCase() === "b") {
      event.preventDefault();
      workspaceStore.setInspectorOpen(!this.workspaceState.inspectorOpen);
      return;
    }
    if (mod && event.altKey && !event.shiftKey) {
      const lowered = event.key.toLowerCase();
      if (lowered === "a") {
        event.preventDefault();
        workspaceStore.setRightTab("ai");
        return;
      }
      if (lowered === "l") {
        event.preventDefault();
        workspaceStore.setRightTab("live");
        return;
      }
      if (lowered === "i") {
        event.preventDefault();
        workspaceStore.setRightTab("inspector");
        return;
      }
    }
    if (mod && event.shiftKey && event.key.toLowerCase() === "o") {
      event.preventDefault();
      this.dispatchEvent(
        new CustomEvent("ravel:focus-project-form", {
          bubbles: true,
          composed: true,
          detail: { mode: "open" },
        }),
      );
      return;
    }
    if (event.key === "?" && !mod && !event.altKey) {
      const target = event.target as HTMLElement | null;
      const tag = target?.tagName ?? "";
      if (tag === "INPUT" || tag === "TEXTAREA" || target?.isContentEditable) {
        return;
      }
      event.preventDefault();
      this.openHelp();
    }
  };

  private openGoto(): void {
    const dialog = this.renderRoot.querySelector<HTMLDialogElement>("#goto");
    if (dialog !== null && !dialog.open) {
      dialog.showModal();
      this.renderRoot
        .querySelector<HTMLInputElement>("#goto-input")
        ?.select();
    }
  }

  private closeGoto(): void {
    this.renderRoot.querySelector<HTMLDialogElement>("#goto")?.close();
  }

  private onGotoSubmit(event: Event): void {
    event.preventDefault();
    const parsed = Number.parseInt(this.gotoText.trim().replace(/^0x/i, ""), 16);
    if (!Number.isFinite(parsed)) return;
    workspaceStore.selectAddress(`0x${parsed.toString(16)}`);
    workspaceStore.openView("assembly");
    this.closeGoto();
  }

  private openHelp(): void {
    const dialog = this.renderRoot.querySelector<HTMLDialogElement>("#help");
    if (dialog !== null && !dialog.open) {
      dialog.showModal();
    }
  }

  private closeHelp(): void {
    const dialog = this.renderRoot.querySelector<HTMLDialogElement>("#help");
    dialog?.close();
  }

  override render(): TemplateResult {
    const workspaceStyle = `--left-w:${this.workspaceState.leftWidth}px;--right-w:${this.workspaceState.rightWidth}px`;
    const launchMode =
      this.projectState.project === null &&
      this.workspaceState.activeView !== "settings";
    return html`
      <ravel-topbar
        .projectState=${this.projectState}
        .uiState=${this.uiState}
        .workspaceState=${this.workspaceState}
      ></ravel-topbar>
      ${launchMode
        ? html`<div class="launch"><ravel-onboarding-panel></ravel-onboarding-panel></div>`
        : ""}
      <div class="main ${launchMode ? "hidden-mode" : ""}" style=${workspaceStyle}>
        <div class="rail" role="toolbar" aria-label="Workspace panels" aria-orientation="vertical">
          <button
            type="button"
            class="rail-btn"
            aria-pressed=${this.workspaceState.explorerOpen ? "true" : "false"}
            aria-label="Toggle explorer panel"
            title="Explorer"
            @click=${this.toggleExplorer}
          >${ICON_FOLDER}</button>
          <span class="rail-sep" aria-hidden="true"></span>
          <button
            type="button"
            class="rail-btn ${this.workspaceState.activeView === "assembly" ? "active-view" : ""}"
            aria-label="Open assembly view"
            title="Assembly (Ctrl+1)"
            @click=${() => workspaceStore.openView("assembly")}
          >${ICON_CODE}</button>
          <button
            type="button"
            class="rail-btn ${this.workspaceState.activeView === "pseudocode" ? "active-view" : ""}"
            aria-label="Open pseudocode view"
            title="Pseudocode (Ctrl+2)"
            @click=${() => workspaceStore.openView("pseudocode")}
          >${ICON_BRACES}</button>
          <button
            type="button"
            class="rail-btn ${this.workspaceState.activeView === "hex" ? "active-view" : ""}"
            aria-label="Open hex view"
            title="Hex (Ctrl+3)"
            @click=${() => workspaceStore.openView("hex")}
          ><span class="rail-hex" aria-hidden="true">0x</span></button>
          <button
            type="button"
            class="rail-btn ${this.workspaceState.activeView === "graph" ? "active-view" : ""}"
            aria-label="Open graph view"
            title="Graph (Ctrl+4)"
            @click=${() => workspaceStore.openView("graph")}
          >${ICON_GRAPH}</button>
          <button
            type="button"
            class="rail-btn ${this.workspaceState.rightTab === "ai" && this.workspaceState.inspectorOpen ? "active-view" : ""}"
            aria-label="Open AI and MCP right panel tab"
            title="AI and MCP panel"
            @click=${() => workspaceStore.setRightTab("ai")}
          >${ICON_SPARK}</button>
          <span class="rail-spacer"></span>
          <button
            type="button"
            class="rail-btn ${this.workspaceState.activeView === "evidence" ? "active-view" : ""}"
            aria-label="Open evidence cabinet"
            title="Evidence cabinet"
            @click=${() => workspaceStore.openView("evidence")}
          >${ICON_ARCHIVE}</button>
          <button
            type="button"
            class="rail-btn ${this.workspaceState.activeView === "release" ? "active-view" : ""}"
            aria-label="Open release center"
            title="Release center"
            @click=${() => workspaceStore.openView("release")}
          >${ICON_SEAL}</button>
          <span class="rail-sep" aria-hidden="true"></span>
          <button
            type="button"
            class="rail-btn"
            aria-pressed=${this.workspaceState.inspectorOpen ? "true" : "false"}
            aria-label="Toggle inspector panel"
            title="Inspector"
            @click=${() => {
              if (this.workspaceState.inspectorOpen && this.workspaceState.rightTab !== "inspector") {
                workspaceStore.setRightTab("inspector");
              } else {
                this.toggleInspector();
              }
            }}
          >${ICON_SLIDERS}</button>
          <button
            type="button"
            class="rail-btn"
            aria-pressed=${this.workspaceState.consoleOpen ? "true" : "false"}
            aria-label="Toggle console panel"
            title="Console"
            @click=${this.toggleConsole}
          >${ICON_TERMINAL}</button>
          <span class="rail-sep" aria-hidden="true"></span>
          <button
            type="button"
            class="rail-btn ${this.workspaceState.activeView === "settings" ? "active-view" : ""}"
            aria-label="Open settings"
            title="Settings"
            @click=${() => workspaceStore.openView("settings")}
          >${ICON_GEAR}</button>
        </div>
        ${this.workspaceState.explorerOpen
          ? html`<div
              class="splitter-v"
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize explorer panel"
              aria-valuetext=${`${this.workspaceState.leftWidth} pixels`}
              tabindex="0"
              @pointerdown=${(e: PointerEvent) => this.beginResize("left", e)}
              @pointermove=${this.onResizeMove}
              @pointerup=${this.onResizeEnd}
              @pointercancel=${this.onResizeEnd}
              @keydown=${(e: KeyboardEvent) => this.onSplitterKey("left", e)}
              @dblclick=${() => this.resetSplitter("left")}
            ></div>`
          : ""}
        ${this.workspaceState.explorerOpen
          ? html`<div class="left"><ravel-project-panel></ravel-project-panel></div>`
          : ""}
        <div class="centre"><ravel-workspace-view></ravel-workspace-view></div>
        ${this.workspaceState.inspectorOpen
          ? html`<div
              class="splitter-v"
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize inspector panel"
              aria-valuetext=${`${this.workspaceState.rightWidth} pixels`}
              tabindex="0"
              @pointerdown=${(e: PointerEvent) => this.beginResize("right", e)}
              @pointermove=${this.onResizeMove}
              @pointerup=${this.onResizeEnd}
              @pointercancel=${this.onResizeEnd}
              @keydown=${(e: KeyboardEvent) => this.onSplitterKey("right", e)}
              @dblclick=${() => this.resetSplitter("right")}
            ></div>`
          : ""}
        ${this.workspaceState.inspectorOpen
          ? html`<div class="right"><ravel-settings-panel></ravel-settings-panel></div>`
          : ""}
      </div>
      ${!launchMode && this.workspaceState.consoleOpen
        ? html`<div
            class="splitter-h"
            role="separator"
            aria-orientation="horizontal"
            aria-label="Resize console panel"
            aria-valuetext=${`${this.workspaceState.bottomHeight} pixels`}
            tabindex="0"
            @pointerdown=${(e: PointerEvent) => this.beginResize("bottom", e)}
            @pointermove=${this.onResizeMove}
            @pointerup=${this.onResizeEnd}
            @pointercancel=${this.onResizeEnd}
            @keydown=${(e: KeyboardEvent) => this.onSplitterKey("bottom", e)}
            @dblclick=${() => this.resetSplitter("bottom")}
          ></div>`
        : ""}
      ${!launchMode && this.workspaceState.consoleOpen
        ? html`<div class="bottom" style=${`height:${this.workspaceState.bottomHeight}px`}><ravel-console-panel></ravel-console-panel></div>`
        : ""}
      <ravel-command-palette></ravel-command-palette>
      <dialog id="help" aria-label="Keyboard shortcuts">
        <h2>Keyboard shortcuts</h2>
        <table>
          ${SHORTCUT_ROWS.map(
            (row) => html`<tr>
              <td>${join(row.keys.map((key) => html`<kbd>${key}</kbd>`), " / ")}</td>
              <td>${row.label}</td>
            </tr>`,
          )}
        </table>
        <p style="color:var(--text-2);font-size:var(--fs-sm)">
          This table is generated from SHORTCUT_ROWS in ravel-app.ts, the same
          list the handlers follow. If a shortcut is not listed here, it is
          not implemented.
        </p>
        <button type="button" @click=${this.closeHelp}>Close</button>
      </dialog>
      <dialog id="goto" aria-label="Go to address">
        <h2>Go to address</h2>
        <form @submit=${this.onGotoSubmit}>
          <input
            id="goto-input"
            class="goto-input"
            type="text"
            placeholder="0x401000"
            aria-label="RVA in hex"
            .value=${this.gotoText}
            @input=${(e: Event) => {
              this.gotoText = (e.target as HTMLInputElement).value;
            }}
          />
          <div class="goto-actions">
            <button type="submit">Go</button>
            <button type="button" @click=${this.closeGoto}>Cancel</button>
          </div>
        </form>
      </dialog>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-app": RavelApp;
  }
}
