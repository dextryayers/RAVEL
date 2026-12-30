/**
 * `ravel-project-panel` - left explorer host for PHASE-01 (PLAN §33).
 *
 * Real create/open/close flows against `project-store` (Rust). No binary
 * import exists yet (PHASE-02): this panel manages *projects* only, and
 * says so. Error state renders the App. B.4 message + hint verbatim.
 *
 * Public contract: `focusOpenDir()` / `focusCreateDir()` move keyboard
 * focus into the named form (used by the shell shortcuts/actions).
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import type { ApiError } from "../contracts/dto.js";
import { ipc } from "../services/ipc-client.js";
import {
  projectStore,
  type ProjectState,
} from "../stores/project-store.js";
import { uiStore } from "../stores/ui-store.js";
import { workspaceStore } from "../stores/workspace-store.js";

@customElement("ravel-project-panel")
export class RavelProjectPanel extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private createDir = "";
  @state() private createName = "";
  @state() private openDirValue = "";
  @state() private importPath = "";
  @state() private rawBase = "";
  @state() private rawArch = "";
  @state() private busy = false;
  @state() private formError: ApiError | null = null;

  private unsubscribe: (() => void) | null = null;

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
    .binaries-zone {
      border-bottom: 1px solid var(--border-strong);
      background: var(--bg-2);
      box-shadow: inset 0 1px 0 var(--border-strong);
    }
    .zone-title {
      padding: var(--sp-3) var(--sp-3) 0;
      color: var(--text-3);
      font: 700 var(--fs-xs) var(--font-mono);
      letter-spacing: 0.12em;
      text-transform: uppercase;
    }
    h3 {
      margin: 0 0 var(--sp-2);
      font-size: var(--fs-sm);
      font-weight: 600;
    }
    p.hint {
      margin: 0 0 var(--sp-2);
      color: var(--text-2);
      font-size: var(--fs-sm);
    }
    label {
      display: block;
      margin: var(--sp-2) 0 4px;
      font-size: var(--fs-xs);
      color: var(--text-2);
    }
    input[type="text"] {
      width: 100%;
      height: var(--control-h);
      padding: 0 var(--sp-2);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-0);
      color: var(--text-1);
      font-family: var(--font-mono);
      font-size: var(--fs-sm);
    }
    input[type="text"]:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    .row {
      display: flex;
      gap: var(--sp-2);
      margin-top: var(--sp-2);
    }
    button {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 6px;
      height: var(--control-h);
      padding: 0 var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      cursor: pointer;
      transition:
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out);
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
      color: var(--on-accent);
      font-weight: 600;
    }
    button.primary:hover:not(:disabled) {
      background: var(--accent-strong);
    }
    .grow {
      flex: 1;
    }
    .error-box {
      margin: var(--sp-3);
      padding: var(--sp-3);
      border: 1px solid var(--err);
      border-radius: var(--r-panel);
      background: var(--bg-2);
      font-size: var(--fs-sm);
    }
    .error-box .code {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      color: var(--err);
      letter-spacing: 0.06em;
    }
    .error-box .hint {
      color: var(--text-2);
      margin-top: 4px;
    }
    dl {
      margin: 0;
      font-size: var(--fs-sm);
    }
    dt {
      color: var(--text-3);
      font-size: var(--fs-xs);
      margin-top: var(--sp-2);
    }
    dt:first-child {
      margin-top: 0;
    }
    dd {
      margin: 0;
      word-break: break-all;
    }
    .mono {
      font-family: var(--font-mono);
      font-variant-numeric: tabular-nums;
    }
    .status-line {
      font-size: var(--fs-sm);
      color: var(--text-2);
    }
    .status-line.error {
      color: var(--err);
      font-weight: 600;
    }
    details.raw {
      margin-top: var(--sp-3);
    }
    details.raw summary {
      cursor: pointer;
      color: var(--text-2);
      font-size: var(--fs-sm);
    }
    details.raw summary:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    .image-list {
      display: flex;
      flex-direction: column;
      gap: 4px;
    }
    .image-item {
      display: flex;
      flex-direction: column;
      align-items: stretch;
      gap: 2px;
      height: auto;
      padding: var(--sp-2);
      text-align: left;
      white-space: normal;
    }
    .image-item[aria-current="true"] {
      border-color: var(--accent);
    }
    .image-name {
      font-weight: 600;
      overflow-wrap: anywhere;
    }
    .image-meta {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      color: var(--text-3);
      overflow-wrap: anywhere;
    }
    .explorer-list {
      display: flex;
      flex-direction: column;
      gap: 2px;
      max-height: 220px;
      overflow-y: auto;
    }
    .explorer-item {
      display: block;
      width: 100%;
      min-height: 28px;
      padding: 4px 6px;
      border: 1px solid transparent;
      border-radius: var(--r-control);
      background: transparent;
      color: var(--text-1);
      text-align: left;
      cursor: pointer;
    }
    .explorer-item:hover {
      border-color: var(--accent-dim);
      background: var(--accent-wash);
    }
    .explorer-item:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    .explorer-primary {
      display: block;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .explorer-secondary {
      display: block;
      color: var(--text-3);
      font: var(--fs-xs) var(--font-mono);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    details.explorer {
      margin-top: var(--sp-3);
    }
    details.explorer summary {
      cursor: pointer;
      color: var(--text-2);
      font-size: var(--fs-sm);
    }
    details.explorer summary:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    .truncation {
      margin-top: 4px;
      color: var(--text-3);
      font-size: var(--fs-xs);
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
    this.unsubscribe = projectStore.subscribe((s) => {
      this.projectState = s;
      if (s.lastError !== null) {
        this.formError = s.lastError;
      }
    });
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.unsubscribe?.();
    this.unsubscribe = null;
  }

  /** Move keyboard focus to the Open-project directory input. */
  focusOpenDir(): void {
    const el = this.renderRoot.querySelector<HTMLInputElement>("#open-dir");
    el?.focus();
    el?.select();
  }

  /** Move keyboard focus to the Create-project directory input. */
  focusCreateDir(): void {
    const el = this.renderRoot.querySelector<HTMLInputElement>("#create-dir");
    el?.focus();
    el?.select();
  }

  private get connected(): boolean {
    return this.projectState.status === "connected";
  }

  private async pickInto(target: "create" | "open"): Promise<void> {
    let picked: string | null;
    try {
      picked = await ipc.pickProjectDir();
    } catch (error) {
      uiStore.log(
        "project.pick_dir",
        "error",
        error instanceof Error ? error.message : "folder picker failed",
      );
      return;
    }
    if (picked === null) {
      return;
    }
    if (target === "create") {
      this.createDir = picked;
    } else {
      this.openDirValue = picked;
    }
  }

  private async onCreate(event: Event): Promise<void> {
    event.preventDefault();
    const dir = this.createDir.trim();
    const name = this.createName.trim();
    if (dir === "" || name === "") {
      this.formError = {
        code: "PARSE",
        message: "Directory and project name are both required.",
        retryable: false,
      };
      return;
    }
    this.busy = true;
    this.formError = null;
    const result = await projectStore.create(dir, name);
    this.busy = false;
    if (result.ok) {
      uiStore.log("project.create", "ok", `${result.value.name} @ ${dir}`);
    } else {
      this.formError = result.error;
      uiStore.log("project.create", "error", result.error.message);
    }
  }

  private async onOpen(event: Event): Promise<void> {
    event.preventDefault();
    const dir = this.openDirValue.trim();
    if (dir === "") {
      this.formError = {
        code: "PARSE",
        message: "Project directory is required.",
        retryable: false,
      };
      return;
    }
    this.busy = true;
    this.formError = null;
    const result = await projectStore.open(dir);
    this.busy = false;
    if (result.ok) {
      uiStore.log("project.open", "ok", `${result.value.name} @ ${dir}`);
    } else {
      this.formError = result.error;
      uiStore.log("project.open", "error", result.error.message);
    }
  }

  private async onClose(): Promise<void> {
    this.busy = true;
    const result = await projectStore.close();
    this.busy = false;
    if (result.ok) {
      uiStore.log("project.close", "ok", result.value ? "closed" : "nothing was open");
    } else {
      uiStore.log("project.close", "error", result.error.message);
    }
  }

  private async pickBinaryIntoImport(): Promise<void> {
    let picked: string | null;
    try {
      picked = await ipc.pickBinaryFile();
    } catch (error) {
      uiStore.log(
        "binary.pick_file",
        "error",
        error instanceof Error ? error.message : "file picker failed",
      );
      return;
    }
    if (picked !== null) {
      this.importPath = picked;
    }
  }

  private async onImport(event: Event): Promise<void> {
    event.preventDefault();
    const path = this.importPath.trim();
    if (path === "") {
      this.formError = {
        code: "PARSE",
        message: "Binary file path is required.",
        retryable: false,
      };
      return;
    }
    this.busy = true;
    this.formError = null;
    const base = this.rawBase.trim();
    const arch = this.rawArch.trim();
    const result = await projectStore.importBinary(
      path,
      base === "" ? undefined : base,
      arch === "" ? undefined : arch,
    );
    this.busy = false;
    if (result.ok) {
      for (const img of result.value) {
        uiStore.log(
          "binary.import",
          "ok",
          `${img.format}${img.arch !== undefined ? "/" + img.arch : ""} ${img.sha256.slice(0, 12)}… (${img.symbols_count} symbols, ${img.strings_count} strings)`,
        );
        for (const note of img.notes) {
          uiStore.log("binary.import", "info", note);
        }
      }
      workspaceStore.openView("assembly");
    } else {
      this.formError = result.error;
      uiStore.log("binary.import", "error", result.error.message);
    }
  }

  private async onSelectImage(id: string): Promise<void> {
    const next =
      this.projectState.selectedImageId === id ? null : id;
    this.busy = true;
    const result = await projectStore.selectImage(next);
    this.busy = false;
    if (result.ok && next !== null) {
      workspaceStore.openView("assembly");
    }
    if (!result.ok) {
      this.formError = result.error;
      uiStore.log("image.select", "error", result.error.message);
    }
  }

  private async onRetryConnect(): Promise<void> {
    this.busy = true;
    this.formError = null;
    const result = await projectStore.connect();
    this.busy = false;
    if (result.ok) {
      uiStore.log("backend.connect", "ok", `api v${result.value.api_version}`);
    } else {
      this.formError = result.error;
      uiStore.log("backend.connect", "error", result.error.message);
    }
  }

  private statusLine(): TemplateResult {
    const s = this.projectState;
    if (s.status === "connected") {
      return html``;
    }
    if (s.status === "connecting") {
      return html`<div class="status-line" role="status">Contacting backend</div>`;
    }
    return html`<div class="status-line error" role="alert">Backend unreachable</div>`;
  }

  private errorBox(): TemplateResult {
    const e = this.formError;
    if (e === null) {
      return html``;
    }
    return html`<div class="error-box" role="alert">
      <div class="code">${e.code}${e.retryable ? " · retryable" : ""}</div>
      <div>${e.message}</div>
      ${e.hint !== undefined ? html`<div class="hint">${e.hint}</div>` : ""}
    </div>`;
  }

  private currentProjectCard(): TemplateResult {
    const p = this.projectState.project;
    if (p === null) {
      return html``;
    }
    return html`
      <section aria-label="Current project">
        <h3>Current project</h3>
        <dl>
          <dt>Name</dt>
          <dd>${p.name}</dd>
          <dt>Directory</dt>
          <dd class="mono">${p.dir}</dd>
          <dt>Project ID</dt>
          <dd class="mono">${p.id}</dd>
          <dt>Schema / integrity</dt>
          <dd>
            v${p.schema_version} ·
            ${p.integrity_ok ? html`<span style="color:var(--ok)">integrity OK</span>` : html`<span style="color:var(--err)">integrity FAILED</span>`}
          </dd>
        </dl>
        <div class="row">
          <button type="button" class="grow" ?disabled=${this.busy} @click=${this.onClose}>
            Close project
          </button>
        </div>
      </section>
    `;
  }

  private importSection(): TemplateResult {
    if (this.projectState.project === null) {
      return html``;
    }
    const canImport = this.connected && !this.busy;
    const browseTitle = ipc.isTauri
      ? "Browse for a binary file"
      : "File picker is available in the desktop app only";
    return html`
      <section aria-label="Import binary">
        <h3>Import binary</h3>
        <p class="hint">
          Loaded statically (never executed) with size/count caps.
          ELF/PE/Mach-O detected by magic; archives expand to members.
        </p>
        <form @submit=${this.onImport}>
          <label for="import-path">File path</label>
          <input
            id="import-path"
            class="mono"
            type="text"
            autocomplete="off"
            spellcheck="false"
            placeholder="/path/to/binary"
            .value=${this.importPath}
            ?disabled=${!canImport}
            @input=${(e: Event) => {
              this.importPath = (e.target as HTMLInputElement).value;
            }}
          />
          <details class="raw">
            <summary>Raw firmware (analyst-supplied)</summary>
            <label for="raw-base">Load base (hex, e.g. 0x08000000)</label>
            <input
              id="raw-base"
              class="mono"
              type="text"
              autocomplete="off"
              spellcheck="false"
              placeholder="0x08000000"
              .value=${this.rawBase}
              ?disabled=${!canImport}
              @input=${(e: Event) => {
                this.rawBase = (e.target as HTMLInputElement).value;
              }}
            />
            <label for="raw-arch">Architecture</label>
            <input
              id="raw-arch"
              class="mono"
              type="text"
              autocomplete="off"
              spellcheck="false"
              placeholder="arm / riscv32 / x86_64…"
              .value=${this.rawArch}
              ?disabled=${!canImport}
              @input=${(e: Event) => {
                this.rawArch = (e.target as HTMLInputElement).value;
              }}
            />
          </details>
          <div class="row">
            <button
              type="button"
              title=${browseTitle}
              ?disabled=${!ipc.isTauri || this.busy}
              @click=${() => void this.pickBinaryIntoImport()}
            >
              Browse…
            </button>
            <button type="submit" class="primary grow" ?disabled=${!canImport}>
              Import binary
            </button>
          </div>
        </form>
      </section>
    `;
  }

  private imagesSection(): TemplateResult {
    if (this.projectState.project === null) {
      return html``;
    }
    const images = this.projectState.images;
    if (images === null) {
      return html`<section aria-label="Imported images">
        <h3>Images</h3>
        <p class="hint" role="status">Loading images…</p>
      </section>`;
    }
    if (images.length === 0) {
      return html`<section aria-label="Imported images">
        <h3>Images</h3>
        <p class="hint">No binaries imported yet.</p>
      </section>`;
    }
    return html`
      <section aria-label="Imported images">
        <h3>Images (${images.length})</h3>
        <div class="image-list">
          ${images.map((img) => {
            const base =
              img.source_path.split(/[\\/]/).filter((p) => p !== "").pop() ??
              img.source_path;
            const selected = this.projectState.selectedImageId === img.id;
            return html`<button
              type="button"
              class="image-item"
              aria-current=${selected ? "true" : "false"}
              ?disabled=${this.busy}
              @click=${() => void this.onSelectImage(img.id)}
            >
              <span class="image-name">${base}</span>
              <span class="image-meta">
                ${img.format}${img.arch !== undefined ? "/" + img.arch : ""} ·
                ${img.size_bytes} B · sha ${img.sha256.slice(0, 10)}…
              </span>
              <span class="image-meta">
                ${img.sections_count} sect · ${img.symbols_count} sym ·
                ${img.strings_count} str
              </span>
            </button>`;
          })}
        </div>
      </section>
    `;
  }

  private analysisExplorerSection(): TemplateResult {
    const detail = this.projectState.imageDetail;
    if (detail === null) {
      return html``;
    }
    const candidates = this.projectState.disassembly?.candidates ?? [];
    const symbols = detail.symbols;
    const strings = detail.strings;
    const maxRows = 100;
    const jump = (rva: string): void => {
      workspaceStore.selectAddress(rva);
      workspaceStore.openView("assembly");
    };
    return html`
      <section aria-label="Analysis explorers">
        <h3>Analysis explorers</h3>
        <p class="hint">Select an evidence row to synchronize the workbench RVA.</p>
        <details class="explorer" open>
          <summary>Functions (${candidates.length})</summary>
          ${candidates.length === 0
            ? html`<p class="hint">Run disassembly to discover function candidates.</p>`
            : html`<div class="explorer-list">
                ${candidates.slice(0, maxRows).map((candidate) => html`
                  <button class="explorer-item" type="button" @click=${() => jump(candidate.entry_rva)}>
                    <span class="explorer-primary">${candidate.name ?? "sub_" + candidate.entry_rva}</span>
                    <span class="explorer-secondary">${candidate.entry_rva} · ${candidate.confidence}</span>
                  </button>
                `)}
              </div>
              ${candidates.length > maxRows ? html`<div class="truncation">Showing ${maxRows} of ${candidates.length} candidates.</div>` : ""}`}
        </details>
        <details class="explorer">
          <summary>Symbols (${symbols.length}${detail.symbols_truncated ? "+" : ""})</summary>
          ${symbols.length === 0
            ? html`<p class="hint">No symbols were returned by the loader.</p>`
            : html`<div class="explorer-list">
                ${symbols.slice(0, maxRows).map((symbol) => html`
                  <button class="explorer-item" type="button" ?disabled=${symbol.rva === undefined} @click=${() => symbol.rva === undefined ? undefined : jump(symbol.rva)}>
                    <span class="explorer-primary">${symbol.demangled ?? symbol.name}</span>
                    <span class="explorer-secondary">${symbol.rva ?? "no RVA"} · ${symbol.binding}</span>
                  </button>
                `)}
              </div>
              ${detail.symbols_truncated ? html`<div class="truncation">Backend returned a bounded symbol page.</div>` : ""}`}
        </details>
        <details class="explorer">
          <summary>Strings (${strings.length}${detail.strings_truncated ? "+" : ""})</summary>
          ${strings.length === 0
            ? html`<p class="hint">No strings were extracted.</p>`
            : html`<div class="explorer-list">
                ${strings.slice(0, maxRows).map((string) => html`
                  <button class="explorer-item" type="button" @click=${() => jump(string.rva)}>
                    <span class="explorer-primary">${string.text}</span>
                    <span class="explorer-secondary">${string.rva} · ${string.encoding}</span>
                  </button>
                `)}
              </div>
              ${detail.strings_truncated ? html`<div class="truncation">Backend returned a bounded string page.</div>` : ""}`}
        </details>
      </section>
    `;
  }

  override render(): TemplateResult {
    const canUseForms = this.connected && !this.busy;
    const browseTitle = ipc.isTauri
      ? "Browse for folder"
      : "Folder picker is available in the desktop app only";
    return html`
      <header>Project</header>
      <section aria-label="Backend connection">
        ${this.statusLine()}
        ${this.connected
          ? ""
          : html`<div class="row">
              <button
                type="button"
                class="grow"
                ?disabled=${this.busy}
                @click=${this.onRetryConnect}
              >
                Retry connection
              </button>
            </div>`}
      </section>
      ${this.errorBox()} ${this.currentProjectCard()}
      <section aria-label="Create project">
        <h3>Create project</h3>
        <p class="hint">
          A project is a directory holding <span class="mono">project.sqlite</span> plus
          artifacts/backups/exports (PLAN App. F.1).
        </p>
        <form @submit=${this.onCreate}>
          <label for="create-dir">Directory</label>
          <input
            id="create-dir"
            class="mono"
            type="text"
            autocomplete="off"
            spellcheck="false"
            placeholder="/path/to/project"
            .value=${this.createDir}
            ?disabled=${!canUseForms}
            @input=${(e: Event) => {
              this.createDir = (e.target as HTMLInputElement).value;
            }}
          />
          <label for="create-name">Project name</label>
          <input
            id="create-name"
            type="text"
            autocomplete="off"
            placeholder="My investigation"
            .value=${this.createName}
            ?disabled=${!canUseForms}
            @input=${(e: Event) => {
              this.createName = (e.target as HTMLInputElement).value;
            }}
          />
          <div class="row">
            <button
              type="button"
              title=${browseTitle}
              ?disabled=${!ipc.isTauri || this.busy}
              @click=${() => void this.pickInto("create")}
            >
              Browse…
            </button>
            <button type="submit" class="primary grow" ?disabled=${!canUseForms}>
              Create project
            </button>
          </div>
        </form>
      </section>
      <section aria-label="Open project">
        <h3>Open project</h3>
        <form @submit=${this.onOpen}>
          <label for="open-dir">Project directory</label>
          <input
            id="open-dir"
            class="mono"
            type="text"
            autocomplete="off"
            spellcheck="false"
            placeholder="/path/to/project"
            .value=${this.openDirValue}
            ?disabled=${!canUseForms}
            @input=${(e: Event) => {
              this.openDirValue = (e.target as HTMLInputElement).value;
            }}
          />
          <div class="row">
            <button
              type="button"
              title=${browseTitle}
              ?disabled=${!ipc.isTauri || this.busy}
              @click=${() => void this.pickInto("open")}
            >
              Browse…
            </button>
            <button type="submit" class="primary grow" ?disabled=${!canUseForms}>
              Open project
            </button>
          </div>
        </form>
      </section>
      ${this.projectState.project !== null
        ? html`<div class="binaries-zone">
            <div class="zone-title">Binaries in this project</div>
            ${this.importSection()} ${this.imagesSection()}
          </div>`
        : ""}
      ${this.analysisExplorerSection()}
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-project-panel": RavelProjectPanel;
  }
}
