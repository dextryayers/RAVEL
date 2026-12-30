/**
 * Evidence Cabinet surface (PHASE-15).
 *
 * Entries are held only for this panel session until the backend preview
 * validates them. Saving writes one verified JSON bundle under the open
 * project's exports/cases/ directory through the Rust service.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import type {
  ApiError,
  CaseBundlePreviewDto,
  CaseBundlePreviewRequest,
  EvidenceEntryDto,
} from "../contracts/dto.js";
import { IpcError, ipc } from "../services/ipc-client.js";
import { projectStore, type ProjectState } from "../stores/project-store.js";
import { uiStore } from "../stores/ui-store.js";

function toError(error: unknown): ApiError {
  if (error instanceof IpcError) return error.api;
  return {
    code: "INTERNAL",
    message: error instanceof Error ? error.message : "Case preview could not be created.",
    retryable: false,
    hint: "Open a project in the desktop app and retry.",
  };
}

type Confidence = "high" | "medium" | "low" | "unknown";

@customElement("ravel-evidence-cabinet")
export class RavelEvidenceCabinet extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private entries: EvidenceEntryDto[] = [];
  @state() private selectedId: string | null = null;
  @state() private preview: CaseBundlePreviewDto | null = null;
  @state() private error: ApiError | null = null;
  @state() private busy = false;
  @state() private notebookRevision = 1;

  @state() private entryId = "";
  @state() private claim = "";
  @state() private confidence: Confidence = "unknown";
  @state() private source = "";
  @state() private locator = "";
  @state() private redactionText = "";

  private unsubscribe: (() => void) | null = null;

  static override styles = css`
    :host {
      display: block;
      height: 100%;
      min-width: 0;
      min-height: 0;
      overflow: auto;
      background: var(--bg-0);
      color: var(--text-1);
    }
    .wrap { padding: var(--sp-3); }
    header {
      display: flex;
      justify-content: space-between;
      align-items: flex-start;
      gap: var(--sp-4);
      margin-bottom: var(--sp-5);
    }
    h2, h3 { margin: 0; }
    h2 { font-size: var(--fs-title); }
    h3 { font-size: var(--fs-sm); font-weight: 600; }
    .badge {
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      color: var(--text-2);
      font: var(--fs-xs) var(--font-mono);
      padding: 6px 10px;
      white-space: nowrap;
    }
    .layout {
      display: grid;
      grid-template-columns: minmax(0, 1.25fr) minmax(300px, .75fr);
      gap: var(--sp-4);
      align-items: start;
    }
    .card {
      border: 1px solid var(--border);
      border-radius: var(--r-dialog);
      background: var(--bg-1);
      padding: var(--sp-4);
    }
    .card + .card { margin-top: var(--sp-4); }
    .card p { margin: var(--sp-2) 0 0; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.55; }
    .rail { border-left: 3px solid var(--accent); background: var(--accent-wash); padding: var(--sp-3); }
    .empty {
      display: grid;
      place-items: center;
      min-height: 220px;
      margin-top: var(--sp-4);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      color: var(--text-2);
      text-align: center;
      padding: var(--sp-5);
    }
    .empty strong { display: block; color: var(--text-1); }
    .empty p { margin: var(--sp-2) auto 0; max-width: 480px; }
    .list { display: grid; gap: var(--sp-2); margin-top: var(--sp-4); }
    .entry {
      display: grid;
      grid-template-columns: minmax(0, 1fr) auto auto;
      gap: var(--sp-2);
      align-items: center;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-0);
      padding: var(--sp-3);
    }
    .entry.selected { border-color: var(--accent-dim); background: var(--accent-wash); }
    .entry-main { min-width: 0; }
    .entry-id { font: 600 var(--fs-sm) var(--font-mono); overflow-wrap: anywhere; }
    .entry-claim {
      margin-top: 4px;
      color: var(--text-2);
      font-size: var(--fs-sm);
      line-height: 1.45;
      overflow-wrap: anywhere;
    }
    .confidence {
      border: 1px solid var(--border-strong);
      border-radius: var(--r-control);
      padding: 3px 8px;
      color: var(--text-2);
      font: var(--fs-xs) var(--font-mono);
      white-space: nowrap;
    }
    form { display: grid; gap: var(--sp-3); margin-top: var(--sp-4); }
    label { display: grid; gap: 6px; color: var(--text-2); font-size: var(--fs-sm); font-weight: 600; }
    input, select, textarea {
      min-height: var(--control-h);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-0);
      color: var(--text-1);
      padding: 7px var(--sp-3);
      font: var(--fs-sm) var(--font-ui);
    }
    textarea { min-height: 72px; resize: vertical; font-family: var(--font-mono); }
    button {
      min-height: var(--control-h);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      padding: 0 var(--sp-3);
      cursor: pointer;
      font-weight: 600;
    }
    button:hover:not(:disabled) { border-color: var(--accent-dim); background: var(--accent-wash); }
    button:focus-visible, input:focus-visible, select:focus-visible, textarea:focus-visible {
      outline: var(--focus-ring);
      outline-offset: 2px;
    }
    button:disabled { cursor: not-allowed; opacity: .55; }
    .actions { display: flex; flex-wrap: wrap; gap: var(--sp-2); margin-top: var(--sp-4); }
    .detail { display: grid; gap: var(--sp-2); margin-top: var(--sp-3); font-size: var(--fs-sm); }
    .detail div { padding: 9px 0; border-top: 1px solid var(--border); }
    .detail span { display: block; color: var(--text-3); font: var(--fs-xs) var(--font-mono); text-transform: uppercase; }
    .detail p { margin: 4px 0 0; overflow-wrap: anywhere; }
    .hash { font-family: var(--font-mono); overflow-wrap: anywhere; }
    .error { border-left: 3px solid var(--err); background: var(--bg-2); padding: var(--sp-3); }
    .error p { margin: 4px 0 0; }
    .mono { font-family: var(--font-mono); }
    @media (max-width: 860px) {
      .wrap { padding: var(--sp-4); }
      header { display: block; }
      .badge { display: inline-block; margin-top: var(--sp-3); }
      .layout { grid-template-columns: 1fr; }
      .entry { grid-template-columns: 1fr; }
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
    this.unsubscribe = projectStore.subscribe((state) => {
      this.projectState = state;
      if (state.project === null) {
        this.entries = [];
        this.selectedId = null;
        this.preview = null;
        this.notebookRevision = 1;
      }
    });
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.unsubscribe?.();
    this.unsubscribe = null;
  }

  private get projectOpen(): boolean {
    return this.projectState.project !== null;
  }

  private addEntry(event: Event): void {
    event.preventDefault();
    this.error = null;
    const entry: EvidenceEntryDto = {
      id: this.entryId.trim(),
      claim: this.claim.trim(),
      confidence: this.confidence,
      provenance: {
        source: this.source.trim(),
        locator: this.locator.trim(),
      },
    };
    if (entry.id === "" || entry.claim === "" || entry.provenance.source === "" || entry.provenance.locator === "") {
      this.error = {
        code: "PARSE",
        message: "Evidence requires an id, claim, source, and locator.",
        retryable: false,
      };
      return;
    }
    if (this.entries.some((candidate) => candidate.id === entry.id)) {
      this.error = {
        code: "PARSE",
        message: `Evidence id ${entry.id} already exists in this session notebook.`,
        retryable: false,
      };
      return;
    }
    this.entries = [...this.entries, entry];
    this.selectedId = entry.id;
    this.preview = null;
    this.notebookRevision += 1;
    this.entryId = "";
    this.claim = "";
    this.source = "";
    this.locator = "";
    uiStore.log("evidence.cabinet", "ok", `Added session evidence: ${entry.id}`);
  }

  private removeEntry(id: string): void {
    this.entries = this.entries.filter((entry) => entry.id !== id);
    if (this.selectedId === id) this.selectedId = this.entries[0]?.id ?? null;
    this.preview = null;
    this.notebookRevision += 1;
    uiStore.log("evidence.cabinet", "info", `Removed session evidence: ${id}`);
  }

  private buildRequest(): CaseBundlePreviewRequest | null {
    const project = this.projectState.project;
    if (project === null) return null;
    return {
      case_id: `project-${project.id}`,
      notebook_revision: this.notebookRevision,
      entries: this.entries,
      redaction_tokens: this.redactionText
        .split(/\r?\n/)
        .map((token) => token.trim())
        .filter((token) => token !== ""),
    };
  }

  private applyBundle(bundle: CaseBundlePreviewDto): void {
    this.preview = bundle;
    this.entries = bundle.entries;
    this.selectedId = bundle.entries[0]?.id ?? null;
    this.notebookRevision = bundle.notebook_revision;
  }

  private async createPreview(): Promise<void> {
    const request = this.buildRequest();
    if (request === null) return;
    this.busy = true;
    this.error = null;
    try {
      const preview = await ipc.caseBundlePreview(request);
      this.preview = preview;
      uiStore.log(
        "evidence.cabinet",
        "ok",
        `Case preview ready: entries=${preview.entry_count}, persisted=false`,
      );
    } catch (error) {
      this.preview = null;
      this.error = toError(error);
      uiStore.log("evidence.cabinet", "error", this.error.message);
    } finally {
      this.busy = false;
    }
  }

  private async saveCaseBundle(): Promise<void> {
    const request = this.buildRequest();
    if (request === null) return;
    this.busy = true;
    this.error = null;
    try {
      const saved = await ipc.saveCaseBundle(request);
      this.applyBundle(saved);
      uiStore.log(
        "evidence.cabinet",
        "ok",
        `Case bundle saved: entries=${saved.entry_count}, persisted=true`,
      );
    } catch (error) {
      this.preview = null;
      this.error = toError(error);
      uiStore.log("evidence.cabinet", "error", this.error.message);
    } finally {
      this.busy = false;
    }
  }

  private async loadSavedCaseBundle(): Promise<void> {
    const project = this.projectState.project;
    if (project === null) return;
    this.busy = true;
    this.error = null;
    try {
      const loaded = await ipc.loadCaseBundle(`project-${project.id}`);
      this.applyBundle(loaded);
      uiStore.log(
        "evidence.cabinet",
        "ok",
        `Saved case bundle loaded: entries=${loaded.entry_count}, persisted=true`,
      );
    } catch (error) {
      this.preview = null;
      this.error = toError(error);
      uiStore.log("evidence.cabinet", "error", this.error.message);
    } finally {
      this.busy = false;
    }
  }

  private renderEntries(): TemplateResult {
    if (this.entries.length === 0) {
      return html`
        <div class="empty" aria-live="polite">
          <div>
            <strong>No evidence in this session notebook</strong>
            <p>Add a claim only with its source and locator. Unprovenanced notes are not evidence.</p>
          </div>
        </div>
      `;
    }
    return html`
      <div class="list" aria-label="Session evidence entries">
        ${this.entries.map(
          (entry) => html`
            <article class="entry ${entry.id === this.selectedId ? "selected" : ""}">
              <div class="entry-main">
                <div class="entry-id">${entry.id}</div>
                <div class="entry-claim">${entry.claim}</div>
              </div>
              <span class="confidence">${entry.confidence}</span>
              <span>
                <button
                  type="button"
                  aria-pressed=${entry.id === this.selectedId ? "true" : "false"}
                  aria-label=${`Select evidence ${entry.id}`}
                  @click=${() => {
                    this.selectedId = entry.id;
                  }}
                >
                  Details
                </button>
                <button
                  type="button"
                  aria-label=${`Remove evidence ${entry.id}`}
                  @click=${() => this.removeEntry(entry.id)}
                >
                  Remove
                </button>
              </span>
            </article>
          `,
        )}
      </div>
    `;
  }

  private renderDetail(): TemplateResult {
    const entry = this.entries.find((candidate) => candidate.id === this.selectedId) ?? this.entries[0];
    if (entry === undefined) {
      return html`<p>No entry selected.</p>`;
    }
    return html`
      <div class="detail">
        <div><span>Claim</span><p>${entry.claim}</p></div>
        <div><span>Confidence</span><p class="mono">${entry.confidence}</p></div>
        <div><span>Source</span><p>${entry.provenance.source}</p></div>
        <div><span>Locator</span><p class="mono">${entry.provenance.locator}</p></div>
      </div>
    `;
  }

  override render(): TemplateResult {
    const project = this.projectState.project;
    const canPreview = this.projectOpen && this.entries.length > 0 && !this.busy;
    return html`
      <div class="wrap" aria-busy=${this.busy ? "true" : "false"}>
        <header>
          <div>
            <h2>Evidence cabinet</h2>
          </div>
          <span class="badge">${project === null ? "no project open" : `${this.entries.length} session entries`}</span>
        </header>

        ${this.error !== null
          ? html`
              <section class="card error" role="alert">
                <h3>Evidence action failed</h3>
                <p>${this.error.message}</p>
                ${this.error.hint !== undefined ? html`<p>${this.error.hint}</p>` : ""}
              </section>
            `
          : ""}

        <div class="layout">
          <main class="card">
            <div class="rail">
              <h3>Session notebook</h3>
              <p>
                Entries live in this panel session until saved. Backend
                preview validates, sorts, and redacts them; Save writes the
                verified bundle under the project's exports/cases/ folder.
              </p>
            </div>
            ${this.projectOpen ? this.renderEntries() : html`
              <div class="empty" aria-live="polite">
                <div>
                  <strong>Open a project first</strong>
                  <p>Evidence preview requires an open project so the case identity and audit context are real.</p>
                </div>
              </div>
            `}
            <div class="actions">
              <button type="button" ?disabled=${!canPreview} @click=${this.createPreview}>
                ${this.busy ? "Working…" : "Validate export preview"}
              </button>
              <button type="button" ?disabled=${!canPreview} @click=${this.saveCaseBundle}>
                Save case bundle
              </button>
              <button
                type="button"
                ?disabled=${!this.projectOpen || this.busy}
                @click=${this.loadSavedCaseBundle}
              >
                Reload saved bundle
              </button>
            </div>
            ${this.preview !== null
              ? html`
                  <section aria-label="Case bundle result">
                    <h3>${this.preview.persisted ? "Saved bundle" : "Preview result"}</h3>
                    <div class="detail">
                      <div><span>Status</span><p>${this.preview.export_ready ? "export-ready preview" : "not export-ready"} · persisted: ${String(this.preview.persisted)}</p></div>
                      <div><span>Schema / revision</span><p class="mono">${this.preview.schema_revision} / ${this.preview.notebook_revision}</p></div>
                      <div><span>Entries</span><p>${this.preview.entry_count}</p></div>
                      <div><span>Integrity</span><p class="hash">${this.preview.integrity}</p></div>
                      <div><span>Disclosure</span><p>${this.preview.disclosure}</p></div>
                    </div>
                  </section>
                `
              : ""}
          </main>

          <aside>
            <form class="card" @submit=${this.addEntry}>
              <h3>Add evidence</h3>
              <p>Provenance is mandatory. A locator should identify an address, symbol, file-relative artifact, or prior evidence record.</p>
              <label>
                Evidence id
                <input
                  required
                  .value=${this.entryId}
                  @input=${(event: Event) => {
                    this.entryId = (event.target as HTMLInputElement).value;
                  }}
                  placeholder="entry-point"
                />
              </label>
              <label>
                Claim
                <textarea
                  required
                  .value=${this.claim}
                  @input=${(event: Event) => {
                    this.claim = (event.target as HTMLTextAreaElement).value;
                  }}
                  placeholder="Observed claim, without secrets"
                ></textarea>
              </label>
              <label>
                Confidence
                <select
                  .value=${this.confidence}
                  @change=${(event: Event) => {
                    this.confidence = (event.target as HTMLSelectElement).value as Confidence;
                  }}
                >
                  <option value="unknown">unknown</option>
                  <option value="low">low</option>
                  <option value="medium">medium</option>
                  <option value="high">high</option>
                </select>
              </label>
              <label>
                Source
                <input
                  required
                  .value=${this.source}
                  @input=${(event: Event) => {
                    this.source = (event.target as HTMLInputElement).value;
                  }}
                  placeholder="binary-loader"
                />
              </label>
              <label>
                Locator
                <input
                  required
                  .value=${this.locator}
                  @input=${(event: Event) => {
                    this.locator = (event.target as HTMLInputElement).value;
                  }}
                  placeholder="rva:0x401000"
                />
              </label>
              <button type="submit" ?disabled=${!this.projectOpen}>Add to session notebook</button>
              ${!this.projectOpen ? html`<p>Disabled until a project is open.</p>` : ""}
            </form>

            <section class="card">
              <h3>Selected evidence</h3>
              ${this.renderDetail()}
              <label>
                Redaction tokens, one per line
                <textarea
                  .value=${this.redactionText}
                  @input=${(event: Event) => {
                    this.redactionText = (event.target as HTMLTextAreaElement).value;
                  }}
                  placeholder="exact secret value"
                ></textarea>
              </label>
              <p>Tokens are sent only with the preview request and replaced before the bundle digest is computed.</p>
            </section>
          </aside>
        </div>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-evidence-cabinet": RavelEvidenceCabinet;
  }
}
