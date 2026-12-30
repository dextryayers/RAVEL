/**
 * `ravel-centre-panel` - dashboard and centre workspace host.
 *
 * Renders the states reachable from store state only: connecting,
 * backend unreachable, connected with no project, project overview,
 * and the image detail surface when an image is selected. Every value
 * shown comes from the project store; nothing is simulated.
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
import { workspaceStore } from "../stores/workspace-store.js";

function svgIcon(paths: string): TemplateResult {
  return html`<svg
    width="20"
    height="20"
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

const ICON_CODE = svgIcon(
  '<path d="M8 8 3.5 12 8 16"/><path d="m16 8 4.5 4L16 16"/><path d="M13.5 5l-3 14"/>',
);
const ICON_GRAPH = svgIcon(
  '<circle cx="6" cy="6" r="2.5"/><circle cx="18" cy="8" r="2.5"/><circle cx="9" cy="18" r="2.5"/><path d="M8.2 7.2 15.6 7.8M7 8.3l1.3 7M16.4 10.1 11.1 16.3"/>',
);
const ICON_SHIELD = svgIcon(
  '<path d="M12 3.5 5 6v5c0 4.5 3 7.7 7 9.5 4-1.8 7-5 7-9.5V6z"/><path d="m9 11.8 2.2 2.2 4-4.2"/>',
);

@customElement("ravel-centre-panel")
export class RavelCentrePanel extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private busy = false;

  private unsubscribe: (() => void) | null = null;

  static override styles = css`
    @keyframes rise {
      from {
        opacity: 0;
        transform: translateY(10px);
      }
      to {
        opacity: 1;
        transform: translateY(0);
      }
    }
    @keyframes shimmer {
      from { background-position: 200% 0; }
      to { background-position: -100% 0; }
    }
    @keyframes spin {
      to { transform: rotate(360deg); }
    }
    @keyframes ping-ring {
      0% {
        opacity: 0.55;
        transform: scale(1);
      }
      80%, 100% {
        opacity: 0;
        transform: scale(1.35);
      }
    }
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
      width: 100%;
      max-width: 920px;
      margin: 0 auto;
      padding: var(--sp-8) var(--sp-6);
    }
    .rise {
      animation: rise var(--dur-slow) var(--ease-out) both;
    }
    .d1 { animation-delay: 40ms; }
    .d2 { animation-delay: 110ms; }
    .d3 { animation-delay: 190ms; }
    .d4 { animation-delay: 280ms; }
    .hero {
      display: flex;
      flex-direction: column;
      align-items: flex-start;
      gap: var(--sp-3);
      margin-bottom: var(--sp-6);
    }
    .logo-wrap {
      position: relative;
      width: 68px;
      height: 68px;
    }
    .logo-wrap::after {
      content: "";
      position: absolute;
      inset: 0;
      border-radius: 18px;
      border: 1.5px solid var(--accent);
      opacity: 0;
      pointer-events: none;
    }
    .connecting .logo-wrap::after {
      animation: ping-ring 1.6s var(--ease-out) infinite;
    }
    .logo {
      width: 68px;
      height: 68px;
      border-radius: 18px;
      border: 1px solid var(--border-strong);
      box-shadow: var(--shadow-card);
    }
    .logo.dim {
      filter: grayscale(0.45);
      opacity: 0.75;
    }
    h1 {
      margin: 0;
      font-size: 27px;
      font-weight: 800;
      letter-spacing: 0.01em;
      line-height: 1.15;
    }
    .subtitle {
      margin: 0;
      color: var(--accent-2);
      font-family: var(--font-mono);
      font-size: var(--fs-sm);
      letter-spacing: 0.14em;
      text-transform: uppercase;
    }
    h2 {
      margin: 0 0 var(--sp-2);
      font-size: var(--fs-title);
      font-weight: 650;
    }
    p {
      color: var(--text-2);
      margin: 0;
      max-width: 640px;
      line-height: 1.6;
    }
    .stats {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
      gap: var(--sp-3);
      margin-bottom: var(--sp-4);
    }
    .stat {
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-1);
      padding: var(--sp-4);
      transition:
        transform var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        box-shadow var(--dur-fast) var(--ease-out);
    }
    .stat:hover {
      transform: translateY(-2px);
      border-color: var(--border-strong);
      box-shadow: var(--shadow-card);
    }
    .stat-label {
      color: var(--text-3);
      font-size: var(--fs-xs);
      font-weight: 700;
      letter-spacing: 0.1em;
      text-transform: uppercase;
      margin-bottom: 6px;
    }
    .stat-value {
      font-size: 20px;
      font-weight: 750;
      letter-spacing: -0.01em;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .stat-sub {
      color: var(--text-3);
      font-size: var(--fs-xs);
      margin-top: 3px;
    }
    .features {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
      gap: var(--sp-3);
      margin-top: var(--sp-4);
    }
    .feature-icon {
      display: grid;
      place-items: center;
      width: 38px;
      height: 38px;
      border-radius: 10px;
      background: var(--accent-wash);
      color: var(--accent-2);
      margin-bottom: var(--sp-3);
    }
    .feature h3 {
      margin: 0 0 6px;
      font-size: var(--fs-ui);
      font-weight: 650;
    }
    .feature p {
      font-size: var(--fs-sm);
    }
    .card {
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-1);
      padding: var(--sp-5);
      margin-top: var(--sp-4);
      transition:
        transform var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        box-shadow var(--dur-fast) var(--ease-out);
    }
    .card.feature:hover {
      transform: translateY(-2px);
      border-color: var(--accent-dim);
      box-shadow: var(--shadow-card);
    }
    .card.error {
      border-color: var(--err);
      border-left-width: 3px;
      background: var(--bg-2);
    }
    .head-row {
      display: flex;
      align-items: center;
      gap: var(--sp-3);
      flex-wrap: wrap;
    }
    .pill {
      display: inline-flex;
      align-items: center;
      gap: 6px;
      height: 24px;
      padding: 0 var(--sp-2);
      border-radius: 999px;
      border: 1px solid var(--border);
      background: var(--bg-2);
      color: var(--text-2);
      font-size: var(--fs-xs);
      font-weight: 700;
    }
    .pill .pdot {
      width: 7px;
      height: 7px;
      border-radius: 50%;
      background: var(--ok);
    }
    .pill.bad {
      color: var(--err);
      border-color: var(--err);
    }
    .pill.bad .pdot {
      background: var(--err);
    }
    dl {
      display: grid;
      grid-template-columns: 168px 1fr;
      gap: 8px var(--sp-4);
      margin: 0;
      font-size: var(--fs-sm);
    }
    dt {
      color: var(--text-3);
      font-weight: 600;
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
      margin-top: var(--sp-5);
      flex-wrap: wrap;
    }
    button {
      display: inline-flex;
      align-items: center;
      gap: var(--sp-2);
      min-height: 36px;
      padding: 0 var(--sp-4);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      cursor: pointer;
      font-weight: 600;
      transition:
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        transform var(--dur-fast) var(--ease-out),
        box-shadow var(--dur-fast) var(--ease-out);
    }
    button:hover:not(:disabled) {
      background: var(--bg-3);
      border-color: var(--border-strong);
      transform: translateY(-1px);
    }
    button:active:not(:disabled) {
      transform: translateY(0) scale(0.98);
    }
    button:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    button:disabled {
      opacity: 0.5;
      cursor: not-allowed;
    }
    button.primary {
      background: var(--accent);
      border-color: var(--accent);
      color: var(--on-accent);
      box-shadow: 0 6px 20px rgb(139 124 255 / 35%);
    }
    button.primary:hover:not(:disabled) {
      background: var(--accent-strong);
      border-color: var(--accent-strong);
    }
    .spinner {
      width: 14px;
      height: 14px;
      border-radius: 50%;
      border: 2px solid rgb(14 11 38 / 35%);
      border-top-color: var(--on-accent);
      animation: spin 0.7s linear infinite;
      flex: none;
    }
    .connecting-box {
      display: flex;
      flex-direction: column;
      align-items: flex-start;
      gap: var(--sp-3);
      padding-top: var(--sp-8);
    }
    .skeleton {
      height: 14px;
      border-radius: 6px;
      margin-bottom: var(--sp-2);
      background: linear-gradient(100deg, var(--bg-2) 40%, var(--bg-3) 52%, var(--bg-2) 64%);
      background-size: 200% 100%;
      animation: shimmer 1.4s linear infinite;
    }
    .skeleton.short {
      width: 55%;
    }
    .skel-zone {
      width: min(440px, 100%);
      margin-top: var(--sp-4);
    }
    .code {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      color: var(--err);
      letter-spacing: 0.06em;
      font-weight: 700;
    }
    .ok-text {
      color: var(--ok);
      font-weight: 650;
    }
    .err-text {
      color: var(--err);
      font-weight: 650;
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
      border-radius: 5px;
      padding: 1px 6px;
      background: var(--bg-1);
      color: var(--text-2);
    }
    @media (max-width: 640px) {
      .wrap {
        padding: var(--sp-6) var(--sp-4);
      }
      dl {
        grid-template-columns: 1fr;
      }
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

  private brandMark(downed: boolean): TemplateResult {
    return html`<span class="logo-wrap">
      <img
        class="logo ${downed ? "dim" : ""}"
        src="/logo.png"
        alt=""
        width="68"
        height="68"
      />
    </span>`;
  }

  private disconnectedView(): TemplateResult {
    const e = this.projectState.lastError;
    return html`
      <div class="wrap">
        <div class="hero rise">
          ${this.brandMark(true)}
          <h1>Backend unreachable</h1>
          <p>
            ${ipc.isTauri
              ? "The desktop shell is running, but the RAVEL core did not answer. Your project files are untouched."
              : "This is a plain browser preview. There is no Rust core behind it, so projects cannot be created or opened here. Open the RAVEL desktop app instead."}
          </p>
        </div>
        ${e !== null
          ? html`<div class="card error rise d1" role="alert">
              <div class="code">${e.code}</div>
              <p style="color:var(--text-1);margin-top:6px">${e.message}</p>
              ${e.hint !== undefined ? html`<p class="note">${e.hint}</p>` : ""}
            </div>`
          : ""}
        <div class="row rise d2">
          <button
            type="button"
            class="primary"
            ?disabled=${this.busy}
            @click=${this.onRetry}
          >
            ${this.busy ? html`<span class="spinner" aria-hidden="true"></span>` : ""}
            ${this.busy ? "Retrying" : "Retry connection"}
          </button>
        </div>
      </div>
    `;
  }

  private connectingView(): TemplateResult {
    return html`
      <div class="wrap connecting" role="status" aria-label="Connecting to RAVEL backend">
        <div class="connecting-box">
          ${this.brandMark(false)}
          <h1>Connecting</h1>
          <p>Contacting the RAVEL core.</p>
          <div class="skel-zone" aria-hidden="true">
            <div class="skeleton"></div>
            <div class="skeleton"></div>
            <div class="skeleton short"></div>
            <div class="skeleton"></div>
          </div>
        </div>
      </div>
    `;
  }

  private emptyView(): TemplateResult {
    return html`
      <div class="wrap">
        <div class="hero rise">
          ${this.brandMark(false)}
          <span class="subtitle">Reverse Engineering Workstation</span>
          <h1>RAVEL</h1>
          <p>
            One project is one directory: a versioned database plus
            hash-addressed artifacts. Analysis results, annotations, and
            workspace layout persist there, while raw binaries stay in
            place and are referenced by SHA-256.
          </p>
          <div class="row" style="margin-top:var(--sp-2)">
            <button type="button" class="primary" @click=${() => this.focusForm("create")}>
              Create a project
            </button>
            <button type="button" @click=${() => this.focusForm("open")}>
              Open existing <kbd>Ctrl+Shift+O</kbd>
            </button>
          </div>
        </div>
        <div class="features">
          <div class="card feature rise d1" style="margin-top:0">
            <div class="feature-icon">${ICON_CODE}</div>
            <h3>Static analysis</h3>
            <p>Disassembly, pseudocode, hex inspection, and control-flow graphs with coverage limits stated in the open.</p>
          </div>
          <div class="card feature rise d2" style="margin-top:0">
            <div class="feature-icon">${ICON_GRAPH}</div>
            <h3>Evidence first</h3>
            <p>Binary diff, indicators, and case exports carry their provenance. Nothing is presented as a verdict.</p>
          </div>
          <div class="card feature rise d3" style="margin-top:0">
            <div class="feature-icon">${ICON_SHIELD}</div>
            <h3>Bounded by design</h3>
            <p>Debugger, plugin, and scripting actions stay consent gated with hard caps on resources and time.</p>
          </div>
        </div>
      </div>
    `;
  }

  private statCard(
    label: string,
    value: string,
    sub: string,
    delayClass: string,
  ): TemplateResult {
    return html`<div class="stat rise ${delayClass}">
      <div class="stat-label">${label}</div>
      <div class="stat-value" title=${value}>${value}</div>
      <div class="stat-sub">${sub}</div>
    </div>`;
  }

  private projectView(): TemplateResult {
    const p = this.projectState.project;
    const ping = this.projectState.ping;
    if (p === null) {
      return this.emptyView();
    }
    const created = new Date(p.created_at_ms).toLocaleString();
    const imageCount = this.projectState.images?.length ?? 0;
    return html`
      <div class="wrap">
        <div class="hero rise" style="margin-bottom:var(--sp-5)">
          <div class="head-row">
            <h1>${p.name}</h1>
            ${p.integrity_ok
              ? html`<span class="pill"><span class="pdot"></span>Integrity OK</span>`
              : html`<span class="pill bad"><span class="pdot"></span>Integrity failed</span>`}
          </div>
          <p class="mono" style="font-size:var(--fs-sm)">${p.dir}</p>
        </div>
        <div class="stats">
          ${this.statCard(
            "Images",
            String(imageCount),
            imageCount === 0 ? "No binaries imported yet" : "Imported binaries",
            "d1",
          )}
          ${this.statCard("Schema", `v${p.schema_version}`, "Project format", "d2")}
          ${this.statCard(
            "Backend",
            ping !== null ? `API v${ping.api_version}` : "Pending",
            ping !== null ? `App v${ping.app_version}` : "Versions refreshing",
            "d3",
          )}
          ${this.statCard(
            "Layout",
            this.projectState.layoutJson !== null ? "Saved" : "Unsaved",
            "Stored in the project database",
            "d4",
          )}
        </div>
        <div class="card rise d2">
          <h2>Workspace views</h2>
          <p class="note">Jump straight into a view. Each panel states its own coverage and caps.</p>
          <div class="row" style="margin-top:var(--sp-3)">
            <button type="button" @click=${() => workspaceStore.openView("assembly")}>
              Assembly <kbd>Ctrl+1</kbd>
            </button>
            <button type="button" @click=${() => workspaceStore.openView("pseudocode")}>
              Pseudocode <kbd>Ctrl+2</kbd>
            </button>
            <button type="button" @click=${() => workspaceStore.openView("hex")}>
              Hex <kbd>Ctrl+3</kbd>
            </button>
            <button type="button" @click=${() => workspaceStore.openView("graph")}>
              Graph <kbd>Ctrl+4</kbd>
            </button>
          </div>
        </div>
        <div class="card rise d3">
          <h2>Project details</h2>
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
                : "connected, versions pending refresh"}
            </dd>
          </dl>
        </div>
        <div class="card rise d4">
          <h2>
            ${imageCount === 0
              ? "No binary images yet"
              : `${imageCount} image${imageCount === 1 ? "" : "s"} imported`}
          </h2>
          <p class="note">
            ${imageCount === 0
              ? "Import a binary from the Project panel on the left. ELF, PE, Mach-O, and raw formats load with safety caps and provenance-tagged metadata, statically. Nothing executes."
              : "Select an image in the Project panel on the left to inspect its metadata, sections, symbols, and strings."}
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
