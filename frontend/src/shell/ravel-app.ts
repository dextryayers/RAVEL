/**
 * `ravel-app` — application shell frame (PLAN §15/§33, App. I.2).
 *
 * Owns the fixed PHASE-01 layout (topbar / project / centre / settings /
 * console) that PHASE-06 replaces with Dockview behind this same host
 * interface. Responsibilities here:
 *  - mirror store state into the topbar/panels,
 *  - apply the persisted workspace layout when a project opens and save
 *    theme/density/bottom-panel changes back (debounced, real IPC),
 *  - keyboard shortcuts that are actually implemented (App. I.3 subset):
 *    Ctrl/Cmd+Shift+O focus open-project, "?" help, Esc closes help.
 * Corrupt stored layout degrades to defaults with a log line (§31) —
 * analyst data in the DB is never touched by layout handling.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { isRecord } from "../contracts/dto.js";
import "../panels/centre-panel.js";
import "../panels/console-panel.js";
import "../panels/project-panel.js";
import type { RavelProjectPanel } from "../panels/project-panel.js";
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

@customElement("ravel-app")
export class RavelApp extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private uiState: UiState = uiStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();

  private unsubscribes: Array<() => void> = [];
  private layoutSaveTimer: number | undefined;
  private suppressLayoutSave = false;
  private appliedLayoutForProjectId: string | null = null;

  static override styles = css`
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
    .left {
      width: var(--left-w);
      flex: none;
      border-right: 1px solid var(--border);
      min-height: 0;
      display: flex;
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
      min-height: 0;
      display: flex;
    }
    .right > * {
      flex: 1;
      min-width: 0;
    }
    .bottom {
      height: var(--bottom-h);
      flex: none;
      display: flex;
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
      padding: var(--sp-4);
      max-width: 440px;
      width: calc(100vw - 48px);
    }
    dialog::backdrop {
      background: rgb(0 0 0 / 45%);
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
        "stored layout is not valid JSON — keeping defaults",
      );
      return;
    }
    if (!isRecord(parsed)) {
      uiStore.log(
        "workspace.layout.load",
        "error",
        "stored layout is not an object — keeping defaults",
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
    if (result.ok) {
      uiStore.log("workspace.layout.save", "ok", payload);
    } else {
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

  private onFocusProjectForm = (event: Event): void => {
    const detail = (event as CustomEvent<FocusFormDetail>).detail;
    const panel = this.projectPanel();
    if (panel === null) {
      return;
    }
    if (detail?.mode === "create") {
      panel.focusCreateDir();
    } else {
      panel.focusOpenDir();
    }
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
    if (mod && event.shiftKey && event.key.toLowerCase() === "o") {
      event.preventDefault();
      this.projectPanel()?.focusOpenDir();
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
    return html`
      <ravel-topbar
        .projectState=${this.projectState}
        .uiState=${this.uiState}
        .workspaceState=${this.workspaceState}
      ></ravel-topbar>
      <div class="main" style=${workspaceStyle}>
        ${this.workspaceState.explorerOpen
          ? html`<div class="left"><ravel-project-panel></ravel-project-panel></div>`
          : ""}
        <div class="centre"><ravel-workspace-view></ravel-workspace-view></div>
        ${this.workspaceState.inspectorOpen
          ? html`<div class="right"><ravel-settings-panel></ravel-settings-panel></div>`
          : ""}
      </div>
      ${this.workspaceState.consoleOpen
        ? html`<div class="bottom"><ravel-console-panel></ravel-console-panel></div>`
        : ""}
      <ravel-command-palette></ravel-command-palette>
      <dialog id="help" aria-label="Keyboard shortcuts">
        <h2>Keyboard shortcuts</h2>
        <table>
          <tr>
            <td><kbd>Ctrl</kbd>/<kbd>Cmd</kbd>+<kbd>Shift</kbd>+<kbd>O</kbd></td>
            <td>Focus the Open-project directory field</td>
          </tr>
          <tr>
            <td><kbd>?</kbd></td>
            <td>Open this help</td>
          </tr>
          <tr>
            <td><kbd>Ctrl</kbd>/<kbd>Cmd</kbd>+<kbd>K</kbd></td>
            <td>Open the command palette</td>
          </tr>
          <tr>
            <td><kbd>Ctrl</kbd>/<kbd>Cmd</kbd>+<kbd>1–4</kbd></td>
            <td>Open assembly, pseudocode, hex, or graph</td>
          </tr>
          <tr>
            <td><kbd>Esc</kbd></td>
            <td>Close this dialog (focus returns to the invoker)</td>
          </tr>
          <tr>
            <td><kbd>Tab</kbd> / <kbd>Shift</kbd>+<kbd>Tab</kbd></td>
            <td>Move through controls (visible focus ring)</td>
          </tr>
        </table>
        <p style="color:var(--text-2);font-size:var(--fs-sm)">
          Only shortcuts listed here are implemented in this build — the
          full App. I.3 map arrives with the workspace (PHASE-06).
        </p>
        <button type="button" @click=${this.closeHelp}>Close</button>
      </dialog>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-app": RavelApp;
  }
}
