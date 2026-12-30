/**
 * `ravel-topbar` — application title bar (PLAN §33/App. I.2, 40px).
 *
 * Shows the real backend/project status derived from store state. Every
 * control is a semantic <button> with an accessible name; status is never
 * conveyed by colour alone (dot + text label).
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, property } from "lit/decorators.js";
import type { ProjectState } from "../stores/project-store.js";
import { uiStore, type UiState } from "../stores/ui-store.js";
import {
  workspaceStore,
  type WorkspaceState,
} from "../stores/workspace-store.js";

const STRANDS_ICON = html`<svg
  width="18"
  height="18"
  viewBox="0 0 64 64"
  aria-hidden="true"
  focusable="false"
>
  <rect x="10" y="16" width="30" height="7" rx="3.5" fill="currentColor" />
  <rect x="10" y="28" width="30" height="7" rx="3.5" fill="currentColor" />
  <rect x="10" y="40" width="30" height="7" rx="3.5" fill="currentColor" />
  <path d="M40 19 L52 28" stroke="currentColor" stroke-width="5" stroke-linecap="round" />
  <path d="M40 43 L50 35" stroke="currentColor" stroke-width="5" stroke-linecap="round" />
</svg>`;

@customElement("ravel-topbar")
export class RavelTopbar extends LitElement {
  @property({ type: Object }) projectState!: ProjectState;
  @property({ type: Object }) uiState!: UiState;
  @property({ type: Object }) workspaceState!: WorkspaceState;

  static override styles = css`
    :host {
      display: flex;
      align-items: center;
      gap: var(--sp-3);
      height: var(--topbar-h);
      padding: 0 var(--sp-3);
      background: var(--bg-1);
      border-bottom: 1px solid var(--border);
      color: var(--text-1);
      flex: none;
    }
    .brand {
      display: flex;
      align-items: center;
      gap: var(--sp-2);
      color: var(--accent);
      font-weight: 700;
      letter-spacing: 0.08em;
      font-size: var(--fs-ui);
      white-space: nowrap;
    }
    .project-title {
      min-width: 0;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      color: var(--text-2);
      font-size: var(--fs-sm);
    }
    .spacer {
      flex: 1;
    }
    .chip {
      display: inline-flex;
      align-items: center;
      gap: 6px;
      height: 22px;
      padding: 0 var(--sp-2);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-2);
      font-size: var(--fs-xs);
      white-space: nowrap;
    }
    .dot {
      width: 7px;
      height: 7px;
      border-radius: 50%;
      background: var(--text-3);
      flex: none;
    }
    .dot.ok {
      background: var(--ok);
    }
    .dot.warn {
      background: var(--warn);
    }
    .dot.err {
      background: var(--err);
    }
    button {
      display: inline-flex;
      align-items: center;
      gap: 6px;
      height: var(--control-h);
      padding: 0 var(--sp-2);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      cursor: pointer;
      transition:
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out);
    }
    button:hover {
      border-color: var(--border-strong);
      background: var(--bg-1);
    }
    button[aria-pressed="true"] {
      border-color: var(--accent);
      color: var(--accent);
    }
    button.subtle {
      border-color: transparent;
      background: transparent;
      color: var(--text-2);
    }
    button.subtle:hover {
      border-color: var(--border);
      background: var(--bg-2);
      color: var(--text-1);
    }
    button:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    .kbd {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      color: var(--text-3);
    }
  `;

  private connectionChip(): TemplateResult {
    const s = this.projectState;
    if (s.status === "connected") {
      return html`<span class="chip"><span class="dot ok"></span>Backend connected</span>`;
    }
    if (s.status === "connecting") {
      return html`<span class="chip"><span class="dot warn"></span>Connecting…</span>`;
    }
    if (s.status === "error") {
      return html`<span class="chip"><span class="dot err"></span>Backend error</span>`;
    }
    return html`<span class="chip"><span class="dot"></span>Backend unreachable</span>`;
  }

  private projectChip(): TemplateResult {
    const p = this.projectState.project;
    if (p === null) {
      return html`<span class="chip"><span class="dot"></span>No project</span>`;
    }
    return html`<span class="chip"
      ><span class="dot ok"></span>${p.name} · schema v${p.schema_version}</span
    >`;
  }

  private toggleTheme(): void {
    const next = this.uiState.theme === "dark" ? "light" : "dark";
    uiStore.setTheme(next);
    uiStore.log("ui.theme", "ok", `theme=${next}`);
  }

  private toggleConsole(): void {
    workspaceStore.setConsoleOpen(!this.workspaceState.consoleOpen);
  }

  private toggleExplorer(): void {
    workspaceStore.setExplorerOpen(!this.workspaceState.explorerOpen);
  }

  private toggleInspector(): void {
    workspaceStore.setInspectorOpen(!this.workspaceState.inspectorOpen);
  }

  private openPalette(): void {
    workspaceStore.setCommandPaletteOpen(true);
  }

  override render(): TemplateResult {
    const project = this.projectState.project;
    const themeLabel =
      this.uiState.theme === "dark" ? "Switch to light theme" : "Switch to dark theme";
    return html`
      <span class="brand">${STRANDS_ICON}RAVEL</span>
      <span class="project-title" title=${project?.dir ?? ""}>
        ${project === null
          ? "Reverse Engineering Workstation"
          : `${project.name} — ${project.dir}`}
      </span>
      <span class="spacer"></span>
      ${this.connectionChip()} ${this.projectChip()}
      <button
        type="button"
        class="subtle"
        aria-pressed=${this.workspaceState.consoleOpen ? "true" : "false"}
        aria-label="Toggle console panel"
        title="Toggle console panel"
        @click=${this.toggleConsole}
      >
        Console
      </button>
      <button
        type="button"
        class="subtle"
        aria-pressed=${this.workspaceState.explorerOpen ? "true" : "false"}
        aria-label="Toggle explorer panel"
        title="Toggle explorer panel"
        @click=${this.toggleExplorer}
      >Explorer</button>
      <button
        type="button"
        class="subtle"
        aria-pressed=${this.workspaceState.inspectorOpen ? "true" : "false"}
        aria-label="Toggle inspector panel"
        title="Toggle inspector panel"
        @click=${this.toggleInspector}
      >Inspector</button>
      <button
        type="button"
        class="subtle"
        aria-label="Open command palette"
        title="Open command palette (Ctrl+K)"
        @click=${this.openPalette}
      >Search <span class="kbd">Ctrl+K</span></button>
      <button
        type="button"
        aria-label=${themeLabel}
        title=${themeLabel}
        @click=${this.toggleTheme}
      >
        ${this.uiState.theme === "dark" ? "Light" : "Dark"}
      </button>
      <button
        type="button"
        aria-label="Keyboard shortcuts"
        title="Keyboard shortcuts (?)"
        @click=${() => this.dispatchEvent(new CustomEvent("ravel:help", { bubbles: true, composed: true }))}
      >
        <span aria-hidden="true">?</span><span class="kbd">Shortcuts</span>
      </button>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-topbar": RavelTopbar;
  }
}
