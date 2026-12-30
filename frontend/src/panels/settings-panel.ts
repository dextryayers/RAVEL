/**
 * `ravel-settings-panel` - right inspector host (PLAN §33) for PHASE-01:
 * appearance (real theme/density token swaps), live diagnostics from the
 * backend ping, and the About/authorised-use card. Function/type/symbol
 * inspectors arrive with the workspace in PHASE-07.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { ipc } from "../services/ipc-client.js";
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

@customElement("ravel-settings-panel")
export class RavelSettingsPanel extends LitElement {
  @state() private uiState: UiState = uiStore.getState();
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();

  private unsubscribes: Array<() => void> = [];

  static override styles = css`
    :host {
      display: flex;
      flex-direction: column;
      min-height: 0;
      height: 100%;
      background: var(--bg-1);
      color: var(--text-1);
      overflow-y: auto;
    }
    header {
      padding: var(--sp-3) var(--sp-3) var(--sp-2);
      font-size: var(--fs-xs);
      font-weight: 700;
      letter-spacing: 0.08em;
      text-transform: uppercase;
      color: var(--text-2);
      border-bottom: 1px solid var(--border);
    }
    section {
      padding: var(--sp-3);
      border-bottom: 1px solid var(--border);
    }
    h3 {
      margin: 0 0 var(--sp-2);
      font-size: var(--fs-sm);
      font-weight: 600;
    }
    .hint {
      color: var(--text-2);
      font-size: var(--fs-sm);
      margin: 0 0 var(--sp-2);
    }
    .segmented {
      display: flex;
      gap: var(--sp-2);
    }
    .segmented button {
      flex: 1;
      display: inline-flex;
      align-items: center;
      justify-content: center;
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
    .segmented button:hover {
      border-color: var(--border-strong);
    }
    .segmented button:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    .segmented button[aria-pressed="true"] {
      border-color: var(--accent);
      color: var(--accent);
      font-weight: 600;
    }
    dl {
      display: grid;
      grid-template-columns: 110px 1fr;
      gap: 5px var(--sp-3);
      margin: 0;
      font-size: var(--fs-sm);
    }
    dt {
      color: var(--text-3);
    }
    dd {
      margin: 0;
      word-break: break-all;
    }
    .mono {
      font-family: var(--font-mono);
      font-variant-numeric: tabular-nums;
    }
    .about p {
      color: var(--text-2);
      font-size: var(--fs-sm);
      margin: 0 0 var(--sp-2);
    }
    .about p:last-child {
      margin-bottom: 0;
    }
    .selection-empty {
      color: var(--text-3);
      font-size: var(--fs-sm);
    }
    .selection-action {
      margin-top: var(--sp-3);
      width: 100%;
      min-height: var(--control-h);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      cursor: pointer;
    }
    .selection-action:hover {
      border-color: var(--accent);
      background: var(--accent-wash);
    }
    .selection-action:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    @keyframes ravel-fade-in {
      from { opacity: 0; }
      to { opacity: 1; }
    }
    :host { animation: ravel-fade-in var(--dur-normal) var(--ease-out) both; }
    button, select {
      transition:
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        color var(--dur-fast) var(--ease-out);
    }
    input:not([type="checkbox"]):not([type="radio"]):not([type="range"]):not([type="file"]),
    select,
    textarea {
      transition:
        border-color var(--dur-fast) var(--ease-out),
        box-shadow var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out);
    }
    input:not([type="checkbox"]):not([type="radio"]):not([type="range"]):not([type="file"]):focus,
    select:focus,
    textarea:focus {
      border-color: var(--accent);
      box-shadow: 0 0 0 3px var(--accent-wash);
      outline: none;
    }
    tbody tr { transition: background var(--dur-fast) var(--ease-out); }
    tbody tr:hover { background: var(--hover-bg); }

    /* Part 2 polish: scrollbars, selection, focus, card motion */
    @keyframes ravel-fade-in {
      from { opacity: 0; }
      to { opacity: 1; }
    }
    * {
      scrollbar-width: thin;
      scrollbar-color: var(--border-strong) transparent;
    }
    ::-webkit-scrollbar { width: 10px; height: 10px; }
    ::-webkit-scrollbar-track { background: transparent; }
    ::-webkit-scrollbar-thumb {
      background: var(--border-strong);
      border-radius: 5px;
      border: 2px solid transparent;
      background-clip: padding-box;
    }
    ::-webkit-scrollbar-thumb:hover {
      background: var(--text-3);
      border: 2px solid transparent;
      background-clip: padding-box;
    }
    ::selection {
      background: var(--accent-wash);
      color: var(--text-1);
    }
    :focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    .card {
      transition:
        border-color var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out);
      animation: ravel-fade-in var(--dur-normal) var(--ease-out) both;
    }
    .card:not(.error):hover {
      border-color: var(--border-strong);
    }
    summary {
      transition: color var(--dur-fast) var(--ease-out);
    }
    summary:hover {
      color: var(--text-1);
    }

  `;

  override connectedCallback(): void {
    super.connectedCallback();
    this.unsubscribes.push(
      uiStore.subscribe((s) => {
        this.uiState = s;
      }),
      projectStore.subscribe((s) => {
        this.projectState = s;
      }),
      workspaceStore.subscribe((s) => {
        this.workspaceState = s;
      }),
    );
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    for (const u of this.unsubscribes) {
      u();
    }
    this.unsubscribes = [];
  }

  private setTheme(theme: Theme): void {
    if (this.uiState.theme === theme) {
      return;
    }
    uiStore.setTheme(theme);
    uiStore.log("ui.theme", "ok", `theme=${theme}`);
  }

  private setDensity(density: Density): void {
    if (this.uiState.density === density) {
      return;
    }
    uiStore.setDensity(density);
    uiStore.log("ui.density", "ok", `density=${density}`);
  }

  private setFontScale(fontScale: FontScale): void {
    if (this.uiState.fontScale === fontScale) {
      return;
    }
    uiStore.setFontScale(fontScale);
    uiStore.log("ui.font_scale", "ok", `fontScale=${fontScale}`);
  }

  private diagnostics(): TemplateResult {
    const ping = this.projectState.ping;
    const project = this.projectState.project;
    const unavailable = html`<span style="color:var(--text-3)">unavailable</span>`;
    return html`
      <section aria-label="Diagnostics">
        <h3>Diagnostics</h3>
        <dl>
          <dt>Environment</dt>
          <dd>${ipc.isTauri ? "Tauri WebView (desktop)" : "Browser preview (no backend)"}</dd>
          <dt>API contract</dt>
          <dd class="mono">
            ${ping !== null ? `v${ping.api_version}` : unavailable}
          </dd>
          <dt>App version</dt>
          <dd class="mono">${ping !== null ? ping.app_version : unavailable}</dd>
          <dt>DB schema</dt>
          <dd class="mono">
            ${ping?.schema_version !== undefined
              ? `v${ping.schema_version}`
              : unavailable}
          </dd>
          <dt>Project</dt>
          <dd>${project !== null ? project.name : "none open"}</dd>
        </dl>
      </section>
    `;
  }

  private selectionInspector(): TemplateResult {
    const rva = this.workspaceState.selectedRva;
    const disassembly = this.projectState.disassembly;
    const detail = this.projectState.imageDetail;
    if (rva === null || (disassembly === null && detail === null)) {
      return html`
        <section aria-label="Selection inspector">
          <h3>Selection inspector</h3>
          <p class="selection-empty">Select a function, symbol, string, instruction, or CFG block to inspect evidence here.</p>
        </section>
      `;
    }
    const instruction = disassembly?.instructions.find((candidate) => candidate.rva === rva);
    const block = disassembly?.blocks.find((candidate) => candidate.start_rva === (this.workspaceState.selectedBlock ?? rva));
    const symbol = detail?.symbols.find((candidate) => candidate.rva === rva);
    const string = detail?.strings.find((candidate) => candidate.rva === rva);
    return html`
      <section aria-label="Selection inspector">
        <h3>Selection inspector</h3>
        <dl>
          <dt>RVA</dt><dd class="mono">${rva}</dd>
          ${instruction !== undefined
            ? html`
                <dt>Instruction</dt><dd class="mono">${instruction.mnemonic} ${instruction.operands.join(", ")}</dd>
                <dt>Flow</dt><dd>${instruction.flow}${instruction.branch_target === undefined ? "" : ` → ${instruction.branch_target}`}</dd>
                <dt>Confidence</dt><dd>${instruction.confidence}</dd>
                <dt>Rationale</dt><dd>${instruction.rationale}</dd>
              `
            : ""}
          ${block !== undefined
            ? html`
                <dt>Basic block</dt><dd class="mono">${block.start_rva} – ${block.end_rva}</dd>
                <dt>Successors</dt><dd class="mono">${block.successors.length === 0 ? "none" : block.successors.join(", ")}</dd>
              `
            : ""}
          ${symbol !== undefined
            ? html`
                <dt>Symbol</dt><dd class="mono">${symbol.demangled ?? symbol.name}</dd>
                <dt>Binding / kind</dt><dd>${symbol.binding} · ${symbol.kind}</dd>
                <dt>Evidence</dt><dd>${symbol.rationale}</dd>
              `
            : ""}
          ${string !== undefined
            ? html`
                <dt>String</dt><dd class="mono">${string.text}</dd>
                <dt>Encoding / entropy</dt><dd>${string.encoding} · ${string.entropy.toFixed(2)}</dd>
              `
            : ""}
          <dt>Types / annotations</dt><dd>not available from current selection contract</dd>
        </dl>
        <button class="selection-action" type="button" @click=${() => workspaceStore.openView("assembly")}>Open synchronized assembly</button>
        <button
          class="selection-action"
          type="button"
          aria-pressed=${workspaceStore.isBookmarked(rva) ? "true" : "false"}
          @click=${() => workspaceStore.toggleBookmark(rva)}
        >${workspaceStore.isBookmarked(rva) ? "Remove bookmark" : "Add bookmark"}</button>
      </section>
    `;
  }

  override render(): TemplateResult {
    const theme = this.uiState.theme;
    const density = this.uiState.density;
    return html`
      <header>Settings</header>
      ${this.selectionInspector()}
      <section aria-label="Appearance">
        <h3>Appearance</h3>
        <p class="hint">Theme and density apply instantly and persist into the open project's workspace layout.</p>
        <div class="segmented" role="group" aria-label="Theme">
          <button
            type="button"
            aria-pressed=${theme === "dark" ? "true" : "false"}
            @click=${() => this.setTheme("dark")}
          >
            Dark
          </button>
          <button
            type="button"
            aria-pressed=${theme === "light" ? "true" : "false"}
            @click=${() => this.setTheme("light")}
          >
            Light
          </button>
        </div>
        <h3 style="margin-top:var(--sp-4)">Density</h3>
        <div class="segmented" role="group" aria-label="Density">
          <button
            type="button"
            aria-pressed=${density === "comfortable" ? "true" : "false"}
            @click=${() => this.setDensity("comfortable")}
          >
            Comfortable
          </button>
          <button
            type="button"
            aria-pressed=${density === "compact" ? "true" : "false"}
            @click=${() => this.setDensity("compact")}
          >
            Compact
          </button>
        </div>
        <h3 style="margin-top:var(--sp-4)">Font scale</h3>
        <div class="segmented" role="group" aria-label="Font scale">
          <button
            type="button"
            aria-pressed=${this.uiState.fontScale === "small" ? "true" : "false"}
            @click=${() => this.setFontScale("small")}
          >Small</button>
          <button
            type="button"
            aria-pressed=${this.uiState.fontScale === "medium" ? "true" : "false"}
            @click=${() => this.setFontScale("medium")}
          >Medium</button>
          <button
            type="button"
            aria-pressed=${this.uiState.fontScale === "large" ? "true" : "false"}
            @click=${() => this.setFontScale("large")}
          >Large</button>
        </div>
      </section>
      ${this.diagnostics()}
      <section class="about" aria-label="About RAVEL">
        <h3>About RAVEL</h3>
        <p>
          AI-native reverse-engineering workstation (Rust core, Tauri shell,
          Lit frontend). Imported binaries are never executed automatically;
          every derived fact carries provenance and confidence.
        </p>
        <p>
          For authorised analysis only: interoperability, security research,
          education, and defence. RAVEL is not affiliated with Ghidra, IDA,
          Binary Ninja, radare2/Rizin/Cutter, Hopper, or JEB.
        </p>
           <p>Workstation build (PHASE-06/07): persisted shell, analysis views, and evidence-linked navigation.</p>
      </section>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-settings-panel": RavelSettingsPanel;
  }
}
