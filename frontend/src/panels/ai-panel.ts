/**
 * Evidence-first AI investigator host (PLAN-1 PHASE-14).
 *
 * The Tauri command prepares bounded static evidence and the analyst's own
 * question; it never calls a model. The panel therefore exposes the prepared
 * context, the selected binary target, and the live embedded MCP tool list
 * instead of fabricating answers, confidence, or provider health.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { IpcError, ipc } from "../services/ipc-client.js";
import type { InvestigationDto } from "../contracts/dto.js";
import { projectStore, type ProjectState } from "../stores/project-store.js";
import { uiStore } from "../stores/ui-store.js";
import {
  workspaceStore,
  type WorkspaceState,
} from "../stores/workspace-store.js";

const SUGGESTED_QUESTIONS: ReadonlyArray<{ label: string; question: string }> = [
  {
    label: "Summarize binary",
    question: "Summarize what this binary does, citing only observed evidence.",
  },
  {
    label: "Suspicious indicators",
    question: "Which suspicious indicators were observed, and what evidence supports each one?",
  },
  {
    label: "Entry point",
    question: "Explain what the entry point establishes from observed evidence.",
  },
  {
    label: "Risky imports",
    question: "List the riskiest imports or APIs and the evidence for each.",
  },
];

@customElement("ravel-ai-panel")
export class RavelAiPanel extends LitElement {
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private question = "";
  @state() private investigation: InvestigationDto | null = null;
  @state() private preparing = false;
  @state() private preparationError: string | null = null;
  @state() private mcpTools: Array<{ name: string; description: string }> | null = null;
  @state() private mcpLoading = false;
  @state() private mcpError: string | null = null;
  private unsubscribes: Array<() => void> = [];

  static override styles = css`
    :host {
      display: block;
      min-width: 0;
      min-height: 0;
      height: 100%;
      overflow: auto;
      background: var(--bg-0);
      color: var(--text-1);
      container-type: inline-size;
    }
    .wrap {
      padding: var(--sp-3);
    }
    header {
      display: flex;
      align-items: flex-start;
      justify-content: space-between;
      gap: var(--sp-4);
      margin-bottom: var(--sp-6);
    }
    h2, h3 { margin: 0; }
    h2 { font-size: var(--fs-title); letter-spacing: -.01em; }
    h3 { font-size: var(--fs-sm); font-weight: 600; }
    .status {
      display: inline-flex;
      align-items: center;
      gap: 8px;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      padding: 6px 10px;
      color: var(--text-2);
      font: var(--fs-xs) var(--font-mono);
      white-space: nowrap;
    }
    .status::before {
      width: 7px;
      height: 7px;
      border-radius: 50%;
      background: var(--text-3);
      content: "";
    }
    .grid {
      display: grid;
      grid-template-columns: minmax(0, 1fr) minmax(240px, .72fr);
      gap: var(--sp-4);
    }
    .card {
      border: 1px solid var(--border);
      border-radius: var(--r-dialog);
      background: var(--bg-1);
      padding: var(--sp-4);
    }
    .card + .card { margin-top: var(--sp-4); }
    .card p {
      margin: var(--sp-2) 0 0;
      color: var(--text-2);
      font-size: var(--fs-sm);
      line-height: 1.55;
    }
    label {
      display: block;
      margin-bottom: var(--sp-2);
      color: var(--text-2);
      font-size: var(--fs-sm);
      font-weight: 600;
    }
    textarea {
      display: block;
      width: 100%;
      min-height: 112px;
      resize: vertical;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-0);
      color: var(--text-1);
      padding: 10px;
      line-height: 1.5;
    }
    textarea:focus { border-color: var(--accent); outline: none; }
    .actions {
      display: flex;
      flex-wrap: wrap;
      gap: var(--sp-2);
      margin-top: var(--sp-3);
    }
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
    button:disabled { cursor: not-allowed; opacity: .55; }
    .primary {
      border-color: var(--accent);
      background: var(--accent);
      color: var(--on-accent);
    }
    dl { margin: var(--sp-3) 0 0; }
    dt {
      margin-top: var(--sp-3);
      color: var(--text-3);
      font: var(--fs-xs) var(--font-mono);
      text-transform: uppercase;
      letter-spacing: .06em;
    }
    dd {
      margin: 4px 0 0;
      color: var(--text-1);
      font: var(--fs-sm) var(--font-mono);
      overflow-wrap: anywhere;
    }
    .disclosure {
      border-left: 3px solid var(--accent);
      background: var(--accent-wash);
      padding: var(--sp-3);
    }
    .disclosure strong { display: block; margin-bottom: 4px; }
    .disclosure p { margin: 0; }
    .empty {
      color: var(--text-3);
      font: var(--fs-sm) var(--font-mono);
    }
    @media (max-width: 760px) {
      .wrap { padding: var(--sp-4); }
      .grid { grid-template-columns: 1fr; }
      header { display: block; }
      .status { margin-top: var(--sp-3); }
    }
    @container (max-width: 760px) {
      .grid { grid-template-columns: 1fr; }
      header { display: block; }
      .status { margin-top: var(--sp-3); }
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
    .target-label {
      display: block;
      margin-top: var(--sp-3);
      color: var(--text-3);
      font: 700 var(--fs-xs) var(--font-mono);
      letter-spacing: 0.06em;
      text-transform: uppercase;
    }
    .target-select {
      width: 100%;
      min-height: 34px;
      margin-top: 6px;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      padding: 0 var(--sp-2);
      font-family: var(--font-mono);
      font-size: var(--fs-sm);
    }
    .panel-sub {
      color: var(--text-2);
      font-size: var(--fs-sm);
      margin: 6px 0 0;
      max-width: 580px;
      line-height: 1.55;
    }
    .chip-row {
      display: flex;
      flex-wrap: wrap;
      gap: var(--sp-2);
      margin-top: var(--sp-3);
    }
    .chip-btn {
      min-height: 28px;
      padding: 0 var(--sp-2);
      font-size: var(--fs-xs);
      border-radius: var(--r-control);
    }
    .tool-list {
      margin-top: var(--sp-2);
    }
    .tool {
      padding: 8px 0;
      border-top: 1px solid var(--border);
    }
    .tool-name {
      font: 700 var(--fs-sm) var(--font-mono);
      color: var(--accent-strong);
    }
    .tool-desc {
      color: var(--text-2);
      font-size: var(--fs-xs);
      margin-top: 2px;
      line-height: 1.45;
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
      workspaceStore.subscribe((state) => {
        this.workspaceState = state;
      }),
      projectStore.subscribe((state) => {
        this.projectState = state;
      }),
    );
    void this.probeMcp();
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    for (const unsubscribe of this.unsubscribes) unsubscribe();
    this.unsubscribes = [];
  }

  private handoffToAssembly(): void {
    workspaceStore.openView("assembly");
    if (this.workspaceState.selectedRva !== null) {
      uiStore.log(
        "ai.context.handoff",
        "info",
        `Selected RVA ${this.workspaceState.selectedRva} opened in Assembly`,
      );
    }
  }

  private async prepareInvestigation(): Promise<void> {
    const imageId = this.projectState.selectedImageId;
    if (imageId === null) {
      this.preparationError = "Select an imported image before preparing evidence.";
      return;
    }
    this.preparing = true;
    this.preparationError = null;
    try {
      this.investigation = await ipc.aiPrepareBinary(imageId, this.question);
      uiStore.log(
        "ai.context.prepare",
        "ok",
        `${this.investigation.context.items.length} evidence items prepared`,
      );
    } catch (error) {
      this.preparationError = error instanceof IpcError
        ? error.api.message
        : error instanceof Error
          ? error.message
          : "The evidence context could not be prepared.";
      uiStore.log("ai.context.prepare", "error", this.preparationError);
    } finally {
      this.preparing = false;
    }
  }

  private askSuggested(question: string): void {
    this.question = question;
    void this.prepareInvestigation();
  }

  private async probeMcp(): Promise<void> {
    this.mcpLoading = true;
    this.mcpError = null;
    try {
      const initialized = await ipc.mcpDispatch({
        jsonrpc: "2.0",
        id: 21,
        method: "initialize",
        params: {
          protocolVersion: "2025-06-18",
          capabilities: {},
          clientInfo: { name: "ravel-desktop-ai-panel", version: "0.1.0" },
        },
      });
      if (initialized === null || initialized.error !== undefined) {
        throw new Error(initialized?.error?.message ?? "MCP initialize returned no response");
      }
      const tools = await ipc.mcpDispatch({
        jsonrpc: "2.0",
        id: 22,
        method: "tools/list",
        params: {},
      });
      const result = tools?.result;
      const records =
        typeof result === "object" && result !== null
          ? (result as Record<string, unknown>)
          : null;
      const list = Array.isArray(records?.["tools"]) ? records["tools"] : null;
      if (tools === null || tools.error !== undefined || list === null) {
        throw new Error(tools?.error?.message ?? "MCP tools/list returned an invalid result");
      }
      this.mcpTools = list.flatMap((item): Array<{ name: string; description: string }> => {
        if (typeof item !== "object" || item === null) return [];
        const record = item as Record<string, unknown>;
        const name = record["name"];
        const description = record["description"];
        if (typeof name !== "string" || name === "") return [];
        return [{ name, description: typeof description === "string" ? description : "" }];
      });
    } catch (error) {
      this.mcpTools = null;
      this.mcpError =
        error instanceof IpcError
          ? error.api.message
          : error instanceof Error
            ? error.message
            : "Embedded MCP session could not be verified.";
    } finally {
      this.mcpLoading = false;
    }
  }

  private renderInvestigation(): TemplateResult {
    if (this.investigation === null) {
      return html``;
    }
    const renderedBytes = new TextEncoder().encode(this.investigation.context.rendered).length;
    return html`
      <section class="card" aria-labelledby="context-title">
        <h3 id="context-title">Prepared evidence context</h3>
        <dl>
          <dt>Evidence items</dt>
          <dd>${this.investigation.context.items.length}</dd>
          <dt>Rendered context</dt>
          <dd>${renderedBytes} bytes (budget ${this.investigation.context.byte_budget})</dd>
          <dt>Truncated</dt>
          <dd>${this.investigation.context.truncated ? "Yes, scope bounded" : "No"}</dd>
          <dt>Investigator question</dt>
          <dd>${this.investigation.question}</dd>
        </dl>
        ${this.investigation.limitations.length > 0
          ? html`<p class="empty">Limitations: ${this.investigation.limitations.join(" ")}</p>`
          : html`<p>Context is ready for a configured provider. No model response has been generated.</p>`}
      </section>
    `;
  }

  private renderSelection(): TemplateResult {
    const project = this.projectState.project;
    const rva = this.workspaceState.selectedRva;
    if (project === null) {
      return html`<div class="empty">Open a project to expose evidence to an investigator.</div>`;
    }
    const selected = (this.projectState.images ?? []).find(
      (img) => img.id === this.projectState.selectedImageId,
    );
    const imageLabel =
      selected === undefined
        ? "No image selected"
        : `${selected.source_path.split(/[\\/]/).filter((p) => p !== "").pop() ?? selected.source_path} (${selected.format}${selected.arch !== undefined ? `/${selected.arch}` : ""})`;
    return html`
      <dl>
        <dt>Project</dt>
        <dd>${project.name}</dd>
        <dt>Target binary</dt>
        <dd>${imageLabel}</dd>
        <dt>Selected RVA</dt>
        <dd>${rva ?? "No address selected"}</dd>
        <dt>Selection state</dt>
        <dd>${rva === null ? "No evidence anchor" : "Address anchor ready"}</dd>
      </dl>
      ${(this.projectState.images ?? []).length > 0
        ? html`<label class="target-label" for="ai-target-image">Analyze image</label>
            <select
              id="ai-target-image"
              class="target-select"
              aria-label="Image to analyze"
              @change=${(e: Event) => {
                const id = (e.target as HTMLSelectElement).value;
                void projectStore.selectImage(id);
              }}
            >
              ${(this.projectState.images ?? []).map((img) => {
                const base =
                  img.source_path.split(/[\\/]/).filter((p) => p !== "").pop() ??
                  img.source_path;
                return html`<option
                  value=${img.id}
                  ?selected=${img.id === this.projectState.selectedImageId}
                >
                  ${base} (${img.format})
                </option>`;
              })}
            </select>`
        : html`<p class="empty">Import a binary from Overview or the Project panel to analyze it here.</p>`}
    `;
  }

  override render(): TemplateResult {
    const canPrepare =
      this.projectState.project !== null &&
      this.projectState.selectedImageId !== null &&
      this.question.trim().length > 0 &&
      !this.preparing;
    const canAsk =
      this.projectState.project !== null &&
      this.projectState.selectedImageId !== null &&
      !this.preparing;
    return html`
      <div class="wrap">
        <header>
          <div>
            <h2>AI investigator</h2>
            <p class="panel-sub">Analyze the selected binary with bounded evidence. The panel prepares context and lists live MCP tools. No provider is called from here.</p>
          </div>
        </header>
        <div class="grid">
          <section class="card" aria-labelledby="question-title">
            <h3 id="question-title">Ask about observed evidence</h3>
            <p>Questions are prepared against bounded RAVEL facts. A provider response will be shown only after it cites evidence ids and passes the validation gate.</p>
            <div class="chip-row" role="group" aria-label="Suggested investigations">
              ${SUGGESTED_QUESTIONS.map(
                (item) => html`<button
                  type="button"
                  class="chip-btn"
                  ?disabled=${!canAsk}
                  @click=${() => this.askSuggested(item.question)}
                >
                  ${item.label}
                </button>`,
              )}
            </div>
            <label for="investigator-question">Question</label>
            <p id="question-hint">Bounded to 2000 bytes. It becomes the investigator question for the prepared context; no provider is called from this panel.</p>
            <textarea
              id="investigator-question"
              aria-describedby="question-hint"
              .value=${this.question}
              placeholder="Example: What does the selected instruction directly establish?"
              @input=${(event: Event) => {
                this.question = (event.target as HTMLTextAreaElement).value;
              }}
            ></textarea>
            <div class="actions">
              <button
                class="primary"
                type="button"
                ?disabled=${!canPrepare}
                aria-disabled=${canPrepare ? "false" : "true"}
                @click=${this.prepareInvestigation}
              >${this.preparing ? "Preparing evidence…" : "Prepare investigation"}</button>
              <button type="button" @click=${this.handoffToAssembly}>Open evidence in Assembly</button>
            </div>
            ${this.preparationError
              ? html`<p class="empty" role="alert">${this.preparationError}</p>`
              : ""}
          </section>
          <aside>
            <section class="card" aria-labelledby="selection-title">
              <h3 id="selection-title">Evidence anchor</h3>
              ${this.renderSelection()}
            </section>
            <section class="card" aria-labelledby="mcp-tools-title">
              <h3 id="mcp-tools-title">Embedded MCP tools</h3>
              <p>
                ${this.mcpLoading
                  ? "Checking the embedded server."
                  : this.mcpTools !== null
                    ? `${this.mcpTools.length} tools negotiated over the embedded session.`
                    : "Tool list unavailable."}
              </p>
              ${this.mcpError !== null
                ? html`<p class="empty" role="alert">${this.mcpError}</p>`
                : ""}
              <div class="tool-list">
                ${this.mcpTools !== null
                  ? this.mcpTools.map(
                      (tool) => html`<div class="tool">
                        <div class="tool-name">${tool.name}</div>
                        ${tool.description !== ""
                          ? html`<div class="tool-desc">${tool.description}</div>`
                          : ""}
                      </div>`,
                    )
                  : ""}
              </div>
              <div class="actions">
                <button type="button" ?disabled=${this.mcpLoading} @click=${() => void this.probeMcp()}>
                  ${this.mcpLoading ? "Checking" : "Refresh tools"}
                </button>
                <button type="button" @click=${() => workspaceStore.openView("mcp")}>Open MCP monitor</button>
                <button type="button" @click=${() => workspaceStore.openView("intelligence")}>Open intelligence</button>
              </div>
            </section>
            <section class="card disclosure" aria-labelledby="disclosure-title" aria-live="polite">
              <strong id="disclosure-title">Honest availability</strong>
              <p>Evidence preparation is connected, but no AI provider is configured in this shell, so no model answer exists yet. No answer, confidence, address, or provider health is fabricated.</p>
            </section>
          </aside>
        </div>
        ${this.renderInvestigation()}
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-ai-panel": RavelAiPanel;
  }
}
