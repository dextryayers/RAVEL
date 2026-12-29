/**
 * `ravel-settings-panel` — right inspector host (PLAN §33) for PHASE-01:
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
import { uiStore, type Density, type Theme, type UiState } from "../stores/ui-store.js";

@customElement("ravel-settings-panel")
export class RavelSettingsPanel extends LitElement {
  @state() private uiState: UiState = uiStore.getState();
  @state() private projectState: ProjectState = projectStore.getState();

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

  override render(): TemplateResult {
    const theme = this.uiState.theme;
    const density = this.uiState.density;
    return html`
      <header>Settings</header>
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
        <p>Foundation build (PHASE-01): workspace, persistence, typed IPC.</p>
      </section>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-settings-panel": RavelSettingsPanel;
  }
}
