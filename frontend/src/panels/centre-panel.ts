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

const ICON_FOLDER = svgIcon(
  '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
);
const ICON_LINK = svgIcon(
  '<path d="M10 14a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7l-1.7 1.7"/><path d="M14 10a5 5 0 0 0-7.5-.5l-3 3a5 5 0 0 0 7 7l1.7-1.7"/>',
);
const ICON_UPLOAD = svgIcon(
  '<path d="M12 16V4m0 0 4 4m-4-4L8 8"/><path d="M4 16.5v3A1.5 1.5 0 0 0 5.5 21h13a1.5 1.5 0 0 0 1.5-1.5v-3"/>',
);

@customElement("ravel-centre-panel")
export class RavelCentrePanel extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private busy = false;
  @state() private importPath = "";
  @state() private importBusy = false;
  @state() private importError: string | null = null;
  @state() private dragOver = false;

  private unsubscribe: (() => void) | null = null;
  private unlistenDrop: (() => void) | null = null;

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
    @keyframes skeleton-pulse {
      0%, 100% { opacity: 0.55; }
      50% { opacity: 1; }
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
      color: var(--text-3);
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
      background: var(--bg-2);
      border: 1px solid var(--border);
      color: var(--text-2);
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
      border-color: var(--accent-dim);
    }
    .card:hover {
      transform: translateY(-2px);
      box-shadow: var(--shadow-card);
    }
    .card.error:hover { transform: none; box-shadow: none; }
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
      border-radius: var(--r-control);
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
        transform var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out);
    }
    button:hover:not(:disabled) {
      transform: translateY(-1px);
      background: var(--bg-3);
      border-color: var(--border-strong);
    }
    button:active:not(:disabled) { transform: translateY(0); }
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
      background: var(--bg-2);
      animation: skeleton-pulse 1.4s ease-in-out infinite;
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
    .path-form {
      display: flex;
      gap: var(--sp-2);
      margin-top: var(--sp-3);
      flex-wrap: wrap;
    }
    .path-form input {
      flex: 1;
      min-width: 220px;
      min-height: 36px;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      padding: 0 var(--sp-3);
      font-family: var(--font-mono);
      font-size: var(--fs-sm);
      transition:
        border-color var(--dur-fast) var(--ease-out),
        box-shadow var(--dur-fast) var(--ease-out);
    }
    .path-form input:focus {
      border-color: var(--accent);
      box-shadow: 0 0 0 3px var(--accent-wash);
      outline: none;
    }
    .dropzone {
      margin-top: var(--sp-3);
      border: 1px solid var(--border-strong);
      border-radius: var(--r-panel);
      background: var(--bg-2);
      color: var(--text-2);
      padding: var(--sp-5);
      text-align: center;
      font-size: var(--fs-sm);
      font-weight: 600;
      transition:
        border-color var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out),
        color var(--dur-fast) var(--ease-out);
    }
    .dropzone.over {
      border-color: var(--accent);
      background: var(--active-bg);
      color: var(--accent-strong);
    }
    .image-rows {
      margin-top: var(--sp-4);
      border-top: 1px solid var(--border);
    }
    .image-row {
      display: flex;
      align-items: center;
      gap: var(--sp-3);
      padding: 10px 0;
      border-bottom: 1px solid var(--border);
    }
    .image-row-main {
      flex: 1;
      min-width: 0;
    }
    .image-row-name {
      font-weight: 650;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .image-row-meta {
      color: var(--text-3);
      font-size: var(--fs-xs);
      font-family: var(--font-mono);
      margin-top: 2px;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .methods {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
      gap: var(--sp-3);
      margin-top: var(--sp-4);
    }
    .method {
      display: flex;
      flex-direction: column;
      align-items: flex-start;
      gap: 4px;
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-2);
      padding: var(--sp-4);
      color: var(--text-1);
      text-align: left;
      cursor: pointer;
      transition:
        border-color var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out);
    }
    .method:hover:not(:disabled) {
      border-color: var(--accent-dim);
      background: var(--bg-3);
    }
    .method:disabled {
      opacity: 0.55;
      cursor: not-allowed;
    }
    .method-icon {
      display: grid;
      place-items: center;
      width: 38px;
      height: 38px;
      border-radius: 10px;
      border: 1px solid var(--border);
      background: var(--bg-1);
      color: var(--accent-strong);
      margin-bottom: var(--sp-2);
    }
    .method-title {
      font-weight: 700;
      font-size: var(--fs-sm);
    }
    .method-desc {
      color: var(--text-3);
      font-size: var(--fs-xs);
      line-height: 1.45;
    }
    .method-form {
      margin-top: var(--sp-2);
      width: 100%;
    }
    .method-form input {
      min-width: 0;
      width: 100%;
    }
    .method.dropzone {
      margin-top: 0;
      padding: var(--sp-4);
      text-align: left;
    }
    @media (max-width: 640px) {
      .wrap {
        padding: var(--sp-6) var(--sp-4);
      }
      dl {
        grid-template-columns: 1fr;
      }
    }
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
    this.unsubscribe = projectStore.subscribe((s) => {
      this.projectState = s;
    });
    if (ipc.isTauri) {
      void import("@tauri-apps/api/window")
        .then(async (mod) => {
          this.unlistenDrop = await mod
            .getCurrentWindow()
            .onDragDropEvent((event) => {
              if (event.payload.type === "drop") {
                const [first] = event.payload.paths;
                if (first !== undefined) {
                  void this.importFromPath(first);
                }
              }
            });
        })
        .catch(() => undefined);
    }
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.unsubscribe?.();
    this.unsubscribe = null;
    this.unlistenDrop?.();
    this.unlistenDrop = null;
  }

  private async importFromPath(path: string): Promise<void> {
    const trimmed = path.trim();
    if (trimmed === "") {
      this.importError = "Binary path is empty.";
      return;
    }
    if (this.importBusy) return;
    this.importBusy = true;
    this.importError = null;
    const result = await projectStore.importBinary(trimmed);
    this.importBusy = false;
    if (result.ok) {
      const first = result.value[0];
      uiStore.log(
        "binary.import",
        "ok",
        `${first?.format ?? "binary"} imported from ${trimmed}`,
      );
      workspaceStore.openView("assembly");
    } else {
      this.importError = result.error.message;
      uiStore.log("binary.import", "error", result.error.message);
    }
  }

  private async browseImport(): Promise<void> {
    try {
      const picked = await ipc.pickBinaryFile();
      if (picked !== null) {
        this.importPath = picked;
        await this.importFromPath(picked);
      }
    } catch (error) {
      this.importError =
        error instanceof Error ? error.message : "File picker failed.";
    }
  }

  private onImportSubmit(event: Event): void {
    event.preventDefault();
    void this.importFromPath(this.importPath);
  }

  private onZoneDrop(event: DragEvent): void {
    event.preventDefault();
    this.dragOver = false;
    const file = event.dataTransfer?.files[0] as
      | (File & { path?: string })
      | undefined;
    const path = file?.path;
    if (path !== undefined && path !== "") {
      void this.importFromPath(path);
    } else {
      this.importError =
        "Drop a file onto the desktop window, or use Browse for a binary.";
    }
  }

  private async openImage(id: string): Promise<void> {
    const result = await projectStore.selectImage(id);
    if (result.ok) {
      workspaceStore.openView("assembly");
    } else {
      this.importError = result.error.message;
    }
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

  private openLaunchPage(): void {
    workspaceStore.openView("onboarding");
    uiStore.log("centre.launch", "info", "Opened launch page from overview");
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
            <button type="button" class="primary" @click=${this.openLaunchPage}>
              Go to launch page
            </button>
            <button type="button" @click=${() => workspaceStore.openView("settings")}>
              Central Settings
            </button>
          </div>
        </div>
        <p class="note rise d1">
          After a project is open, import a binary and the workspace switches
          straight to the live analysis page for that image.
        </p>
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
          <span class="subtitle">Project live</span>
          <div class="head-row">
            <h1>${p.name}</h1>
            ${p.integrity_ok
              ? html`<span class="pill"><span class="pdot"></span>Integrity OK</span>`
              : html`<span class="pill bad"><span class="pdot"></span>Integrity failed</span>`}
          </div>
          <p class="mono" style="font-size:var(--fs-sm)">${p.dir}</p>
        </div>
        <div class="card rise d1" style="margin-top:0">
          <h2>Import a binary</h2>
          <p class="note">
            Three ways: browse for a file, paste a path, or drop a file
            anywhere on this window. Imports load statically and never
            execute. A successful import opens the live Assembly page.
          </p>
          <div class="methods">
            <button
              type="button"
              class="method"
              ?disabled=${this.importBusy || !ipc.isTauri}
              title=${ipc.isTauri
                ? "Browse for a binary file"
                : "File picker is available in the desktop app only"}
              @click=${() => void this.browseImport()}
            >
              <span class="method-icon">${ICON_FOLDER}</span>
              <span class="method-title">${this.importBusy ? "Importing" : "Browse files"}</span>
              <span class="method-desc">Native file picker for ELF, PE, Mach-O, archives, and raw images.</span>
            </button>
            <div class="method">
              <span class="method-icon">${ICON_LINK}</span>
              <span class="method-title">Paste a path</span>
              <form class="path-form method-form" @submit=${this.onImportSubmit}>
                <input
                  type="text"
                  autocomplete="off"
                  spellcheck="false"
                  placeholder="/path/to/binary"
                  aria-label="Binary file path"
                  .value=${this.importPath}
                  ?disabled=${this.importBusy}
                  @input=${(e: Event) => {
                    this.importPath = (e.target as HTMLInputElement).value;
                  }}
                />
                <button type="submit" ?disabled=${this.importBusy}>Import</button>
              </form>
            </div>
            <div
              class="method dropzone ${this.dragOver ? "over" : ""}"
              @dragover=${(e: Event) => {
                e.preventDefault();
                this.dragOver = true;
              }}
              @dragleave=${() => {
                this.dragOver = false;
              }}
              @drop=${this.onZoneDrop}
            >
              <span class="method-icon">${ICON_UPLOAD}</span>
              <span class="method-title">Drop a file</span>
              <span class="method-desc">Drop a binary anywhere on this window to import it.</span>
            </div>
          </div>
          ${this.importError !== null
            ? html`<p class="err-text" role="alert" style="margin-top:var(--sp-3)">${this.importError}</p>`
            : ""}
          ${(this.projectState.images?.length ?? 0) > 0
            ? html`<div class="image-rows">
                ${(this.projectState.images ?? []).map((img) => {
                  const base =
                    img.source_path.split(/[\\/]/).filter((part) => part !== "").pop() ??
                    img.source_path;
                  return html`<div class="image-row">
                    <div class="image-row-main">
                      <div class="image-row-name">${base}</div>
                      <div class="image-row-meta">
                        ${img.format}${img.arch !== undefined ? `/${img.arch}` : ""} · ${img.size_bytes} B · sha ${img.sha256.slice(0, 10)}
                      </div>
                    </div>
                    <button type="button" @click=${() => void this.openImage(img.id)}>
                      Open live
                    </button>
                  </div>`;
                })}
              </div>`
            : ""}
        </div>
        <div class="stats" style="margin-top:var(--sp-4)">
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
            <button type="button" @click=${() => workspaceStore.setRightTab("ai")}>
              AI and MCP panel
            </button>
            <button type="button" @click=${() => workspaceStore.openView("settings")}>
              Central Settings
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
