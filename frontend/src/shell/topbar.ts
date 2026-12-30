/**
 * `ravel-topbar` — application title bar.
 *
 * Brand mark (app logo), centred command palette trigger, real
 * backend/project status derived from store state, and panel toggles.
 * Every control is a semantic <button> with an accessible name; status
 * is never conveyed by colour alone (dot plus text label).
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, property } from "lit/decorators.js";
import type { ProjectState } from "../stores/project-store.js";
import { uiStore, type UiState } from "../stores/ui-store.js";
import {
  workspaceStore,
  type WorkspaceState,
} from "../stores/workspace-store.js";

function svgIcon(paths: string): TemplateResult {
  return html`<svg
    width="17"
    height="17"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    focusable="false"
    .innerHTML=${paths}
  ></svg>`;
}

const ICON_TERMINAL = svgIcon(
  '<rect x="2.5" y="4" width="19" height="16" rx="3"/><path d="M6 9.5 9.5 12 6 14.5"/><path d="M11.5 14.8H17"/>',
);
const ICON_FOLDER = svgIcon(
  '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
);
const ICON_SLIDERS = svgIcon(
  '<path d="M4 6h9M17.5 6H20M4 12h3M11.5 12H20M4 18h11M19.5 18H20"/><circle cx="15" cy="6" r="2"/><circle cx="9.5" cy="12" r="2"/><circle cx="17.5" cy="18" r="2"/>',
);
const ICON_SEARCH = svgIcon(
  '<circle cx="11" cy="11" r="6.5"/><path d="M16 16 21 21"/>',
);
const ICON_SUN = svgIcon(
  '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2.4M12 19.1v2.4M2.5 12h2.4M19.1 12h2.4M4.9 4.9l1.7 1.7M17.4 17.4l1.7 1.7M19.1 4.9l-1.7 1.7M6.6 17.4l-1.7 1.7"/>',
);
const ICON_MOON = svgIcon(
  '<path d="M20 13.4A8.1 8.1 0 1 1 10.6 4a6.6 6.6 0 0 0 9.4 9.4z"/>',
);

@customElement("ravel-topbar")
export class RavelTopbar extends LitElement {
  @property({ type: Object }) projectState!: ProjectState;
  @property({ type: Object }) uiState!: UiState;
  @property({ type: Object }) workspaceState!: WorkspaceState;

  static override styles = css`
    @keyframes pulse-dot {
      0%, 100% { opacity: 1; }
      50% { opacity: 0.35; }
    }
    :host {
      display: flex;
      align-items: center;
      gap: var(--sp-3);
      height: var(--topbar-h);
      padding: 0 var(--sp-3);
      background: var(--bg-1);
      box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.03), inset 0 -1px 0 var(--border);
      color: var(--text-1);
      flex: none;
    }
    .brand {
      display: flex;
      align-items: center;
      gap: var(--sp-2);
      white-space: nowrap;
      user-select: none;
    }
    .brand-logo {
      width: 30px;
      height: 30px;
      border-radius: 8px;
      border: 1px solid var(--border-strong);
      box-shadow: var(--shadow-card);
    }
    .brand-name {
      font-size: 15px;
      font-weight: 800;
      letter-spacing: 0.16em;
      color: var(--text-1);
    }
    .brand-ver {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      color: var(--text-3);
    }
    .project-title {
      min-width: 0;
      max-width: 240px;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      color: var(--text-2);
      font-size: var(--fs-sm);
    }
    .spacer {
      flex: 1;
    }
    .search-btn {
      display: inline-flex;
      align-items: center;
      gap: var(--sp-2);
      width: min(360px, 32vw);
      height: 34px;
      padding: 0 var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-3);
      font-size: var(--fs-sm);
      cursor: pointer;
      transition:
        border-color var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out),
        color var(--dur-fast) var(--ease-out);
    }
    .search-btn:hover {
      border-color: var(--border-strong);
      background: var(--bg-3);
      color: var(--text-2);
    }
    .search-btn .grow {
      flex: 1;
      text-align: left;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .chip {
      display: inline-flex;
      align-items: center;
      gap: 6px;
      height: 24px;
      padding: 0 var(--sp-2);
      border: 1px solid var(--border);
      border-radius: 999px;
      background: var(--bg-2);
      color: var(--text-2);
      font-size: var(--fs-xs);
      font-weight: 600;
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
      animation: pulse-dot 1.2s ease-in-out infinite;
    }
    .dot.err {
      background: var(--err);
    }
    .icon-btn {
      display: inline-grid;
      place-items: center;
      width: 34px;
      height: 34px;
      padding: 0;
      border: 1px solid transparent;
      border-radius: var(--r-control);
      background: transparent;
      color: var(--text-2);
      cursor: pointer;
      transition:
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        color var(--dur-fast) var(--ease-out),
        transform var(--dur-fast) var(--ease-out);
    }
    .icon-btn:hover {
      background: var(--bg-2);
      border-color: var(--border);
      color: var(--text-1);
    }
    .icon-btn:active {
      transform: scale(0.94);
    }
    .icon-btn[aria-pressed="true"] {
      background: var(--accent-wash);
      border-color: var(--accent-dim);
      color: var(--accent-strong);
    }
    .help-mark {
      font-size: 15px;
      font-weight: 700;
      line-height: 1;
    }
    button:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    .kbd {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      color: var(--text-3);
      border: 1px solid var(--border);
      border-bottom-width: 2px;
      border-radius: 4px;
      padding: 1px 5px;
      background: var(--bg-1);
      white-space: nowrap;
    }
  `;

  private connectionChip(): TemplateResult {
    const s = this.projectState;
    if (s.status === "connected") {
      return html`<span class="chip"><span class="dot ok"></span>Backend connected</span>`;
    }
    if (s.status === "connecting") {
      return html`<span class="chip"><span class="dot warn"></span>Connecting</span>`;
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
    const ping = this.projectState.ping;
    const themeLabel =
      this.uiState.theme === "dark" ? "Switch to light theme" : "Switch to dark theme";
    return html`
      <span class="brand">
        <img class="brand-logo" src="/logo.png" alt="" width="30" height="30" />
        <span class="brand-name">RAVEL</span>
        ${ping !== null ? html`<span class="brand-ver">v${ping.app_version}</span>` : ""}
      </span>
      <span class="project-title" title=${project?.dir ?? ""}>
        ${project === null
          ? "Reverse Engineering Workstation"
          : `${project.name} · ${project.dir}`}
      </span>
      <span class="spacer"></span>
      <button
        type="button"
        class="search-btn"
        aria-label="Open command palette"
        title="Open command palette (Ctrl+K)"
        @click=${this.openPalette}
      >
        ${ICON_SEARCH}<span class="grow">Search or run command</span><span class="kbd">Ctrl K</span>
      </button>
      ${this.connectionChip()} ${this.projectChip()}
      <button
        type="button"
        class="icon-btn"
        aria-pressed=${this.workspaceState.explorerOpen ? "true" : "false"}
        aria-label="Toggle explorer panel"
        title="Explorer panel"
        @click=${this.toggleExplorer}
      >
        ${ICON_FOLDER}
      </button>
      <button
        type="button"
        class="icon-btn"
        aria-pressed=${this.workspaceState.inspectorOpen ? "true" : "false"}
        aria-label="Toggle inspector panel"
        title="Inspector panel"
        @click=${this.toggleInspector}
      >
        ${ICON_SLIDERS}
      </button>
      <button
        type="button"
        class="icon-btn"
        aria-pressed=${this.workspaceState.consoleOpen ? "true" : "false"}
        aria-label="Toggle console panel"
        title="Console panel"
        @click=${this.toggleConsole}
      >
        ${ICON_TERMINAL}
      </button>
      <button
        type="button"
        class="icon-btn"
        aria-label=${themeLabel}
        title=${themeLabel}
        @click=${this.toggleTheme}
      >
        ${this.uiState.theme === "dark" ? ICON_SUN : ICON_MOON}
      </button>
      <button
        type="button"
        class="icon-btn"
        aria-label="Keyboard shortcuts"
        title="Keyboard shortcuts (?)"
        @click=${() => this.dispatchEvent(new CustomEvent("ravel:help", { bubbles: true, composed: true }))}
      >
        <span class="help-mark" aria-hidden="true">?</span>
      </button>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-topbar": RavelTopbar;
  }
}
