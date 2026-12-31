/**
 * `ravel-settings-panel` - tabbed right panel for the live workspace.
 *
 * Tabs: selection Inspector (evidence, xrefs, annotations, diagnostics),
 * Live Code (selection-synced conversion in six languages), and AI & MCP
 * (the investigator embedded at panel width). Appearance and layout live
 * in the central Settings view, not here.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { ipc } from "../services/ipc-client.js";
import type { AnnotationDto, XrefDto } from "../contracts/dto.js";
import {
  projectStore,
  type ProjectState,
} from "../stores/project-store.js";
import { uiStore } from "../stores/ui-store.js";
import "./ai-panel.js";
import {
  workspaceStore,
  type WorkspaceState,
} from "../stores/workspace-store.js";

const LIVE_LANGS = [
  { id: "c", label: "C" },
  { id: "cpp", label: "C++" },
  { id: "rust", label: "Rust" },
  { id: "python", label: "Python" },
  { id: "go", label: "Go" },
  { id: "ruby", label: "Ruby" },
] as const;

type LiveLang = (typeof LIVE_LANGS)[number]["id"];

@customElement("ravel-settings-panel")
export class RavelSettingsPanel extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  @state() private liveLang: LiveLang = "c";
  @state() private liveCode = "";
  @state() private liveEntry: string | null = null;
  @state() private liveLoading = false;
  @state() private liveError: string | null = null;
  @state() private liveTypes = 0;
  @state() private liveVars = 0;
  @state() private xrefList: XrefDto[] | null = null;
  @state() private xrefTotal = 0;
  @state() private xrefTruncated = false;
  @state() private annotations: AnnotationDto[] = [];
  @state() private annotationText = "";

  private liveGeneration = 0;
  private liveKey = "";
  private liveTimer: number | undefined;
  private xrefKey = "";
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
    .right-tabs {
      position: sticky;
      top: 0;
      z-index: 2;
      display: flex;
      gap: 4px;
      padding: 8px 10px;
      background: var(--bg-1);
      border-bottom: 1px solid var(--border);
    }
    .right-tab {
      flex: 1;
      position: relative;
      min-height: 32px;
      padding: 0 var(--sp-2);
      border: 1px solid transparent;
      border-radius: var(--r-control);
      background: transparent;
      color: var(--text-2);
      font-weight: 650;
      cursor: pointer;
      transition:
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        color var(--dur-fast) var(--ease-out);
    }
    .right-tab::after {
      content: "";
      position: absolute;
      left: var(--sp-2);
      right: var(--sp-2);
      bottom: 3px;
      height: 2px;
      border-radius: 1px;
      background: var(--accent);
      transform: scaleX(0);
      transform-origin: left center;
      transition: transform var(--dur-normal) var(--ease-spring);
    }
    .right-tab:hover { background: var(--hover-bg); color: var(--text-1); }
    .right-tab[aria-selected="true"] {
      background: var(--active-bg);
      border-color: var(--accent-dim);
      color: var(--accent-strong);
    }
    .right-tab[aria-selected="true"]::after { transform: scaleX(1); }
    .right-tab:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    .ai-section { padding: 0; border-bottom: 0; }
    ravel-ai-panel { display: block; }
    .ai-overview {
      border-bottom: 1px solid var(--border);
      background: var(--bg-2);
      box-shadow: inset 3px 0 0 var(--accent);
    }
    .ai-overview h3 { color: var(--accent-strong); }
    .ai-actions {
      display: flex;
      flex-wrap: wrap;
      gap: var(--sp-2);
      margin-top: var(--sp-3);
    }
    .ai-actions button {
      min-height: var(--control-h);
      padding: 0 var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-1);
      color: var(--text-1);
      font-weight: 650;
      cursor: pointer;
      transition:
        transform var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out);
    }
    .ai-actions button:hover {
      transform: translateY(-1px);
      border-color: var(--accent-dim);
      background: var(--bg-3);
    }
    .ai-actions button:active { transform: translateY(0); }
    .ai-actions button.primary {
      background: var(--accent);
      border-color: var(--accent);
      color: var(--on-accent);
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

    .live-meta {
      color: var(--text-3);
      font-size: var(--fs-xs);
      margin-bottom: var(--sp-2);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .live-langs {
      flex-wrap: wrap;
      margin-bottom: var(--sp-2);
    }
    .live-code {
      margin: 0;
      height: 270px;
      min-height: 120px;
      max-height: 640px;
      overflow: auto;
      resize: vertical;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      line-height: 1.5;
      padding: var(--sp-3);
      white-space: pre;
    }
    .live-actions {
      display: flex;
      flex-wrap: wrap;
      gap: var(--sp-2);
      margin-top: var(--sp-2);
    }
    .live-error {
      color: var(--err);
      font-size: var(--fs-sm);
      margin: var(--sp-2) 0 0;
    }
    .xref-list {
      display: flex;
      flex-wrap: wrap;
      gap: 6px;
      margin: var(--sp-2) 0;
    }
    .xref-btn {
      min-height: 26px;
      padding: 0 var(--sp-2);
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
    }
    .annotations {
      margin-top: var(--sp-3);
    }
    .annotation {
      font-size: var(--fs-sm);
      color: var(--text-2);
      padding: 5px 0;
      border-top: 1px solid var(--border);
      overflow-wrap: anywhere;
    }
    .annotation-form {
      display: flex;
      gap: var(--sp-2);
      margin-top: var(--sp-2);
    }
    .annotation-form input {
      flex: 1;
      min-width: 0;
      min-height: 28px;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      padding: 0 var(--sp-2);
      font-size: var(--fs-sm);
    }
    .annotation-form input:focus {
      border-color: var(--accent);
      outline: none;
      box-shadow: 0 0 0 3px var(--accent-wash);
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
    this.unsubscribes.push(
      projectStore.subscribe((s) => {
        this.projectState = s;
        this.maybeLoadLive();
        this.maybeLoadXrefsAnnotations();
      }),
      workspaceStore.subscribe((s) => {
        this.workspaceState = s;
        this.maybeLoadLive();
        this.maybeLoadXrefsAnnotations();
      }),
    );
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    if (this.liveTimer !== undefined) {
      window.clearTimeout(this.liveTimer);
      this.liveTimer = undefined;
    }
    for (const u of this.unsubscribes) {
      u();
    }
    this.unsubscribes = [];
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

  private liveEntryRva(): string | null {
    const parse = (value: string | undefined | null): number | null => {
      if (value === undefined || value === null || value === "") return null;
      const parsed = value.toLowerCase().startsWith("0x")
        ? Number.parseInt(value, 16)
        : Number.NaN;
      return Number.isFinite(parsed) ? parsed : null;
    };
    const candidates = this.projectState.disassembly?.candidates ?? [];
    const selected = this.workspaceState.selectedRva;
    if (selected !== null) {
      const sel = parse(selected);
      if (sel !== null) {
        const hit = candidates.find((candidate) => {
          const start = parse(candidate.entry_rva);
          const end = parse(candidate.end_rva);
          return start !== null && sel >= start && (end === null || sel < end);
        });
        if (hit !== undefined) return hit.entry_rva;
      }
    }
    const imageEntry = parse(this.projectState.imageDetail?.image.entry_rva);
    if (imageEntry !== null) {
      const exact = candidates.find((c) => parse(c.entry_rva) === imageEntry);
      if (exact !== undefined) return exact.entry_rva;
      const containing = candidates.find((candidate) => {
        const start = parse(candidate.entry_rva);
        const end = parse(candidate.end_rva);
        return start !== null && imageEntry >= start && (end === null || imageEntry < end);
      });
      if (containing !== undefined) return containing.entry_rva;
    }
    const first = candidates[0];
    if (first !== undefined) return first.entry_rva;
    return this.projectState.imageDetail?.image.entry_rva ?? null;
  }

  private maybeLoadLive(): void {
    if (this.liveTimer !== undefined) {
      window.clearTimeout(this.liveTimer);
    }
    this.liveTimer = window.setTimeout(() => {
      this.liveTimer = undefined;
      this.loadLiveNow();
    }, 120);
  }

  private loadLiveNow(): void {
    const imageId = this.projectState.selectedImageId;
    const entry = imageId === null ? null : this.liveEntryRva();
    const key = `${imageId ?? ""}|${entry ?? ""}|${this.liveLang}`;
    if (imageId === null || entry === null) {
      if (this.liveKey !== key) {
        this.liveKey = key;
        this.liveCode = "";
        this.liveEntry = null;
        this.liveError = null;
      }
      return;
    }
    if (key === this.liveKey || this.liveLoading) return;
    this.liveKey = key;
    const generation = ++this.liveGeneration;
    this.liveLoading = true;
    this.liveError = null;
    this.liveEntry = entry;
    void ipc
      .convertPseudocode(imageId, entry, this.liveLang)
      .then((dto) => {
        if (generation !== this.liveGeneration) return;
        this.liveCode = dto.code;
        this.liveEntry = dto.entry_rva;
        this.liveTypes = dto.types_count;
        this.liveVars = dto.variables_count;
        this.liveLoading = false;
      })
      .catch((error: unknown) => {
        if (generation !== this.liveGeneration) return;
        this.liveLoading = false;
        this.liveCode = "";
        this.liveError =
          error instanceof Error ? error.message : "Live code conversion failed.";
      });
  }

  private setLiveLang(language: LiveLang): void {
    if (this.liveLang === language) return;
    this.liveLang = language;
    this.liveKey = "";
    this.maybeLoadLive();
  }

  private async convertWhole(): Promise<void> {
    const imageId = this.projectState.selectedImageId;
    if (imageId === null || this.liveLoading) return;
    const generation = ++this.liveGeneration;
    this.liveLoading = true;
    this.liveError = null;
    try {
      const dto = await ipc.convertAllCode(imageId, this.liveLang, 64);
      if (generation !== this.liveGeneration) return;
      this.liveCode = dto.code;
      this.liveEntry = `${dto.functions.length} functions`;
      this.liveKey = `${imageId}|all|${this.liveLang}`;
    } catch (error) {
      if (generation !== this.liveGeneration) return;
      this.liveCode = "";
      this.liveError =
        error instanceof Error ? error.message : "Whole-program conversion failed.";
    } finally {
      if (generation === this.liveGeneration) {
        this.liveLoading = false;
      }
    }
  }

  private copyLive(): void {
    void navigator.clipboard
      ?.writeText(this.liveCode)
      .then(() => uiStore.log("livecode.copy", "ok", `${this.liveLang} code copied`))
      .catch(() => uiStore.log("livecode.copy", "error", "Clipboard unavailable in this webview"));
  }

  private liveCodeSection(): TemplateResult {
    const imageId = this.projectState.selectedImageId;
    if (imageId === null) {
      return html`
        <section aria-label="Live code">
          <h3>Live code</h3>
          <p class="selection-empty">Import and select a binary to see its recovered code here, synchronized with the current selection.</p>
        </section>
      `;
    }
    const entry = this.liveEntry ?? this.liveEntryRva();
    const displayCode =
      this.liveCode.length > 200_000
        ? `${this.liveCode.slice(0, 200_000)}\n... truncated for display; Copy still copies the full text`
        : this.liveCode;
    return html`
      <section aria-label="Live code">
        <h3>Live code</h3>
        <div class="live-meta mono" title=${entry ?? ""}>
          ${entry === null ? "no function candidate for this selection" : `sub_${entry.replace("0x", "")} · ${entry}`}
        </div>
        <div class="segmented live-langs" role="group" aria-label="Conversion language">
          ${LIVE_LANGS.map(
            (lang) => html`<button
              type="button"
              aria-pressed=${this.liveLang === lang.id ? "true" : "false"}
              @click=${() => this.setLiveLang(lang.id)}
            >
              ${lang.label}
            </button>`,
          )}
        </div>
        ${this.liveLoading ? html`<p class="hint">Converting…</p>` : ""}
        ${this.liveError !== null
          ? html`<p class="live-error" role="alert">${this.liveError}</p>`
          : ""}
        ${this.liveCode !== "" ? html`<pre class="live-code">${displayCode}</pre>` : ""}
        <div class="live-actions">
          <button type="button" ?disabled=${this.liveCode === ""} @click=${this.copyLive}>Copy</button>
          <button type="button" ?disabled=${this.liveLoading} @click=${() => void this.convertWhole()}>Convert whole binary</button>
          <button type="button" @click=${() => workspaceStore.openView("pseudocode")}>Pseudocode tab</button>
        </div>
      </section>
    `;
  }

  private maybeLoadXrefsAnnotations(): void {
    const imageId = this.projectState.selectedImageId;
    const rva = this.workspaceState.selectedRva;
    const key = `${imageId ?? ""}|${rva ?? ""}`;
    if (imageId === null || rva === null) {
      if (this.xrefKey !== key) {
        this.xrefKey = key;
        this.xrefList = null;
        this.xrefTotal = 0;
        this.xrefTruncated = false;
        this.annotations = [];
      }
      return;
    }
    if (key === this.xrefKey) return;
    this.xrefKey = key;
    void ipc
      .imageXrefs(imageId, rva)
      .then((dto) => {
        if (this.xrefKey !== key) return;
        this.xrefList = dto.xrefs;
        this.xrefTotal = dto.total;
        this.xrefTruncated = dto.truncated;
      })
      .catch(() => {
        if (this.xrefKey !== key) return;
        this.xrefList = [];
        this.xrefTotal = 0;
        this.xrefTruncated = false;
      });
    void ipc
      .imageAnnotations(imageId, rva)
      .then((list) => {
        if (this.xrefKey === key) this.annotations = list;
      })
      .catch(() => {
        if (this.xrefKey === key) this.annotations = [];
      });
  }

  private onAddAnnotation(event: Event): void {
    event.preventDefault();
    const imageId = this.projectState.selectedImageId;
    const rva = this.workspaceState.selectedRva;
    const body = this.annotationText.trim();
    if (imageId === null || rva === null || body === "") return;
    void ipc
      .addAnnotation(imageId, rva, "comment", body)
      .then(() => {
        this.annotationText = "";
        this.xrefKey = "";
        this.maybeLoadXrefsAnnotations();
        uiStore.log("annotation.add", "ok", `comment at ${rva}`);
      })
      .catch((error: unknown) => {
        uiStore.log(
          "annotation.add",
          "error",
          error instanceof Error ? error.message : "Annotation could not be saved.",
        );
      });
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
    const num = (value: string | undefined | null): number | null => {
      if (value === undefined || value === null || value === "") return null;
      const parsed = value.toLowerCase().startsWith("0x")
        ? Number.parseInt(value, 16)
        : Number.NaN;
      return Number.isFinite(parsed) ? parsed : null;
    };
    const rvaNum = num(rva);
    const candidate = (disassembly?.candidates ?? []).find((item) => {
      const start = num(item.entry_rva);
      const end = num(item.end_rva);
      return start !== null && rvaNum !== null && rvaNum >= start && (end === null || rvaNum < end);
    });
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
                <dt>Basic block</dt><dd class="mono">${block.start_rva} to ${block.end_rva}</dd>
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
          ${candidate !== undefined
            ? html`
                <dt>Function</dt><dd class="mono">${candidate.name ?? `sub_${candidate.entry_rva.replace("0x", "")}`} ${candidate.entry_rva} to ${candidate.end_rva ?? "?"}</dd>
                <dt>Function confidence</dt><dd>${candidate.confidence}: ${candidate.rationale}</dd>
              `
            : ""}
          <dt>Types / annotations</dt><dd>${this.liveTypes > 0 ? `${this.liveTypes} type hypotheses and ${this.liveVars} variables (experimental, see Live Code)` : "No type hypothesis attached to this selection"}</dd>
          ${this.xrefList !== null
            ? html`<dt>Xrefs</dt><dd>${this.xrefList.length === 0 ? "none recorded in the latest run" : `${this.xrefTotal} source${this.xrefTotal === 1 ? "" : "s"}${this.xrefTruncated ? " (first 200 shown)" : ""}`}</dd>`
            : ""}
        </dl>
        ${this.xrefList !== null && this.xrefList.length > 0
          ? html`<div class="xref-list" role="group" aria-label="Cross references to this address">
              ${this.xrefList.map(
                (xref) => html`<button
                  type="button"
                  class="xref-btn mono"
                  title=${xref.rationale}
                  @click=${() => workspaceStore.selectAddress(xref.from_rva)}
                >
                  ${xref.from_rva} ${xref.kind}
                </button>`,
              )}
            </div>`
          : ""}
        <div class="annotations" aria-label="Annotations at this address">
          ${this.annotations.map(
            (annotation) => html`<div class="annotation">
              <span class="mono">${annotation.kind}</span> ${annotation.body}
              <span class="hint">${annotation.actor}</span>
            </div>`,
          )}
          <form class="annotation-form" @submit=${this.onAddAnnotation}>
            <input
              type="text"
              placeholder=${`Add a comment at ${rva}`}
              aria-label="Annotation body"
              maxlength="2000"
              .value=${this.annotationText}
              @input=${(e: Event) => {
                this.annotationText = (e.target as HTMLInputElement).value;
              }}
            />
            <button type="submit" ?disabled=${this.annotationText.trim() === ""}>Add</button>
          </form>
        </div>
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

  private aiTabSection(): TemplateResult {
    const images = this.projectState.images ?? [];
    const selected =
      images.find((img) => img.id === this.projectState.selectedImageId) ?? null;
    const baseName =
      selected === null
        ? "No binary selected"
        : (selected.source_path.split(/[\\/]/).filter((part) => part !== "").pop() ??
          selected.source_path);
    const rva = this.workspaceState.selectedRva;
    return html`
      <section class="ai-overview" aria-label="AI overview for selected binary">
        <h3>AI and MCP for this binary</h3>
        <p class="hint">
          Evidence stays bounded to observed RAVEL facts. The investigator
          below prepares context and lists live MCP tools; no provider is
          called from this panel and no answer is invented.
        </p>
        <dl>
          <dt>Binary</dt>
          <dd class="mono" title=${selected?.source_path ?? ""}>${baseName}</dd>
          <dt>Format</dt>
          <dd class="mono">
            ${selected === null
              ? "none selected"
              : `${selected.format}${selected.arch !== undefined ? ` / ${selected.arch}` : ""} · ${selected.size_bytes} B`}
          </dd>
          <dt>Selection</dt>
          <dd class="mono">${rva ?? "none (select an instruction first)"}</dd>
          <dt>MCP tools</dt>
          <dd>Live count in the investigator card below</dd>
        </dl>
        <div class="ai-actions">
          <button type="button" class="primary" @click=${() => workspaceStore.openView("ai")}>
            Full AI view
          </button>
          <button type="button" @click=${() => workspaceStore.openView("mcp")}>
            MCP monitor
          </button>
          <button type="button" @click=${() => workspaceStore.openView("intelligence")}>
            Intelligence
          </button>
        </div>
      </section>
      <section class="ai-section" aria-label="AI and MCP">
        <ravel-ai-panel></ravel-ai-panel>
      </section>
    `;
  }

  private onRightTabKeyDown = (event: KeyboardEvent): void => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    const tabs = ["inspector", "live", "ai"] as const;
    const current = tabs.indexOf(this.workspaceState.rightTab);
    const offset = event.key === "ArrowRight" ? 1 : -1;
    const next = tabs[(current + offset + tabs.length) % tabs.length] ?? "inspector";
    event.preventDefault();
    workspaceStore.setRightTab(next);
    queueMicrotask(() => {
      this.renderRoot.querySelector<HTMLButtonElement>(`.right-tab[data-tab="${next}"]`)?.focus();
    });
  };

  override render(): TemplateResult {
    const tab = this.workspaceState.rightTab;
    const tabButton = (id: "inspector" | "live" | "ai", label: string) => html`
      <button
        type="button"
        class="right-tab"
        role="tab"
        data-tab=${id}
        aria-selected=${tab === id ? "true" : "false"}
        @click=${() => workspaceStore.setRightTab(id)}
      >
        ${label}
      </button>
    `;
    return html`
      <div class="right-tabs" role="tablist" aria-label="Right panel" @keydown=${this.onRightTabKeyDown}>
        ${tabButton("inspector", "Inspector")}
        ${tabButton("live", "Live Code")}
        ${tabButton("ai", "AI & MCP")}
      </div>
      ${tab === "inspector"
        ? html`
            ${this.selectionInspector()}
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
              <button class="selection-action" type="button" @click=${() => workspaceStore.openView("settings")}>
                Open central Settings
              </button>
            </section>
          `
        : tab === "live"
          ? html`${this.liveCodeSection()}`
          : this.aiTabSection()}
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-settings-panel": RavelSettingsPanel;
  }
}
