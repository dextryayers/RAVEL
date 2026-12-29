/**
 * `ravel-centre-panel` — centre workspace host (PLAN §33).
 *
 * PHASE-01 renders the honest §32.1 states reachable with a project
 * foundation only: connecting, backend-error/unreachable, connected
 * empty-project, and project-open overview. Assembly/pseudocode/hex/graph
 * panels arrive in PHASE-06/07; this panel is their future host and says
 * so instead of faking viewer chrome.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { ipc } from "../services/ipc-client.js";
import "./image-panel.js";
import {
  projectStore,
  type ProjectState,
} from "../stores/project-store.js";
import { uiStore } from "../stores/ui-store.js";

@customElement("ravel-centre-panel")
export class RavelCentrePanel extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private busy = false;

  private unsubscribe: (() => void) | null = null;

  static override styles = css`
    :host {
      display: flex;
      flex-direction: column;
      min-width: 0;
      min-height: 0;
      height: 100%;
      background: var(--bg-0);
      color: var(--text-1);
      overflow-y: auto;
    }
    .wrap {
      max-width: 720px;
      margin: 0 auto;
      padding: var(--sp-8) var(--sp-6);
      width: 100%;
    }
    h1 {
      margin: 0 0 var(--sp-2);
      font-size: 20px;
      font-weight: 650;
      letter-spacing: -0.01em;
    }
    h2 {
      margin: var(--sp-6) 0 var(--sp-2);
      font-size: var(--fs-ui);
      font-weight: 600;
    }
    p {
      color: var(--text-2);
      margin: 0 0 var(--sp-3);
    }
    .card {
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-1);
      padding: var(--sp-4);
      margin-top: var(--sp-4);
    }
    .card.error {
      border-color: var(--err);
    }
    dl {
      display: grid;
      grid-template-columns: 160px 1fr;
      gap: 6px var(--sp-4);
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
    .row {
      display: flex;
      gap: var(--sp-2);
      margin-top: var(--sp-4);
      flex-wrap: wrap;
    }
    button {
      display: inline-flex;
      align-items: center;
      height: var(--control-h);
      padding: 0 var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      cursor: pointer;
    }
    button:hover:not(:disabled) {
      border-color: var(--border-strong);
    }
    button:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    button:disabled {
      opacity: 0.45;
      cursor: not-allowed;
    }
    button.primary {
      background: var(--accent);
      border-color: var(--accent);
      color: #0b0e14;
      font-weight: 600;
    }
    button.primary:hover:not(:disabled) {
      filter: brightness(1.08);
    }
    .skeleton {
      height: 14px;
      border-radius: 3px;
      background: var(--bg-2);
      margin-bottom: var(--sp-2);
    }
    .skeleton.short {
      width: 55%;
    }
    .code {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      color: var(--err);
      letter-spacing: 0.06em;
    }
    .ok-text {
      color: var(--ok);
    }
    .err-text {
      color: var(--err);
    }
    .note {
      color: var(--text-2);
      font-size: var(--fs-sm);
    }
    kbd {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      border: 1px solid var(--border);
      border-bottom-width: 2px;
      border-radius: 3px;
      padding: 0 4px;
      background: var(--bg-2);
    }
  `;

  override connectedCallback(): void {
    super.connectedCallback();
    this.unsubscribe = projectStore.subscribe((s) => {
      this.projectState = s;
    });
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.unsubscribe?.();
    this.unsubscribe = null;
  }

  private async onRetry(): Promise<void> {
    this.busy = true;
    const result = await projectStore.connect();
    this.busy = false;
    if (result.ok) {
      uiStore.log("backend.connect", "ok", `api v${result.value.api_version}`);
    } else {
      uiStore.log("backend.connect", "error", result.error.message);
    }
  }

  private focusForm(mode: "create" | "open"): void {
    this.dispatchEvent(
      new CustomEvent("ravel:focus-project-form", {
        bubbles: true,
        composed: true,
        detail: { mode },
      }),
    );
  }

  private disconnectedView(): TemplateResult {
    const e = this.projectState.lastError;
    return html`
      <div class="wrap">
        <h1>Backend unreachable</h1>
        <p>
          ${ipc.isTauri
            ? "The desktop shell is running, but the RAVEL core did not answer. Your project files are untouched."
            : "This is a plain browser preview: there is no Rust core behind it, so projects cannot be created or opened here. Open the RAVEL desktop app instead."}
        </p>
        ${e !== null
          ? html`<div class="card error" role="alert">
              <div class="code">${e.code}</div>
              <p style="color:var(--text-1);margin-top:4px">${e.message}</p>
              ${e.hint !== undefined ? html`<p class="note">${e.hint}</p>` : ""}
            </div>`
          : ""}
        <div class="row">
          <button
            type="button"
            class="primary"
            ?disabled=${this.busy}
            @click=${this.onRetry}
          >
            Retry connection
          </button>
        </div>
      </div>
    `;
  }

  private connectingView(): TemplateResult {
    return html`
      <div class="wrap" role="status" aria-label="Connecting to RAVEL backend">
        <h1>Connecting…</h1>
        <p>Contacting the RAVEL core (ping → current project).</p>
        <div class="skeleton"></div>
        <div class="skeleton"></div>
        <div class="skeleton short"></div>
        <div class="skeleton"></div>
        <div class="skeleton short"></div>
      </div>
    `;
  }

  private emptyView(): TemplateResult {
    return html`
      <div class="wrap">
        <h1>No project open</h1>
        <p>
          A RAVEL project is one directory: a versioned SQLite database plus
          hash-addressed artifacts. Analysis results, annotations, and
          workspace layout persist there — raw binaries stay in place,
          referenced by SHA-256.
        </p>
        <div class="row">
          <button type="button" class="primary" @click=${() => this.focusForm("create")}>
            Create a project
          </button>
          <button type="button" @click=${() => this.focusForm("open")}>
            Open existing… <kbd>Ctrl+Shift+O</kbd>
          </button>
        </div>
        <div class="card">
          <h2 style="margin-top:0">What exists in this build</h2>
          <p class="note">
            Project foundation only (PHASE-01): opening/creating real,
            persisted projects over typed IPC. Binary import, disassembly,
            and graphs land in PHASE-02…07 and will appear here as real
            panels — nothing is simulated.
          </p>
        </div>
      </div>
    `;
  }

  private projectView(): TemplateResult {
    const p = this.projectState.project;
    const ping = this.projectState.ping;
    if (p === null) {
      return this.emptyView();
    }
    const created = new Date(p.created_at_ms).toLocaleString();
    return html`
      <div class="wrap">
        <h1>${p.name}</h1>
        <p>Project open. This centre host will hold assembly, pseudocode, hex, and graph panels (PHASE-06/07).</p>
        <div class="card">
          <dl>
            <dt>Project ID</dt>
            <dd class="mono">${p.id}</dd>
            <dt>Directory</dt>
            <dd class="mono">${p.dir}</dd>
            <dt>Created</dt>
            <dd>${created}</dd>
            <dt>Schema version</dt>
            <dd>v${p.schema_version}</dd>
            <dt>Integrity</dt>
            <dd>
              ${p.integrity_ok
                ? html`<span class="ok-text">integrity_check OK</span>`
                : html`<span class="err-text">integrity_check FAILED</span>`}
            </dd>
            <dt>Backend</dt>
            <dd>
              ${ping !== null
                ? `API v${ping.api_version} · app ${ping.app_version}`
                : "connected (versions pending refresh)"}
            </dd>
            <dt>Workspace layout</dt>
            <dd>
              ${this.projectState.layoutJson !== null
                ? "saved in project DB"
                : "not saved yet — changes save automatically"}
            </dd>
          </dl>
        </div>
        <div class="card">
          <h2 style="margin-top:0">
            ${(() => {
              const n = this.projectState.images?.length ?? 0;
              return n === 0
                ? "No binary images yet"
                : `${n} image${n === 1 ? "" : "s"} imported`;
            })()}
          </h2>
          <p class="note">
            ${(this.projectState.images?.length ?? 0) === 0
              ? "Import a binary from the Project panel (left): ELF/PE/Mach-O/raw load with safety caps and provenance-tagged metadata — statically, nothing executes."
              : "Select an image in the Project panel (left) to inspect its metadata, sections, symbols, and strings."}
          </p>
        </div>
      </div>
    `;
  }

  override render(): TemplateResult {
    const s = this.projectState;
    if (s.status === "connecting") {
      return this.connectingView();
    }
    if (s.status === "disconnected" || s.status === "error") {
      return this.disconnectedView();
    }
    if (s.imageDetail !== null) {
      return html`<ravel-image-panel></ravel-image-panel>`;
    }
    return s.project === null ? this.emptyView() : this.projectView();
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-centre-panel": RavelCentrePanel;
  }
}
