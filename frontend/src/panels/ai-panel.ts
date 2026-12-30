/**
 * Evidence-first AI investigator host (PLAN-1 PHASE-14).
 *
 * The Tauri command prepares bounded static evidence and the analyst's own
 * question; it never calls a model. The panel therefore exposes the prepared
 * context and an honest not-connected provider state instead of fabricating
 * answers, confidence, or provider health.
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

@customElement("ravel-ai-panel")
export class RavelAiPanel extends LitElement {
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private question = "";
  @state() private investigation: InvestigationDto | null = null;
  @state() private preparing = false;
  @state() private preparationError: string | null = null;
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
    @keyframes ravel-fade-in {
      from { opacity: 0; }
      to { opacity: 1; }
    }
    :host { animation: ravel-fade-in var(--dur-normal) var(--ease-out) both; }
    button, select {
      transition:
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        color var(--dur-fast) var(--ease-out),
        transform var(--dur-fast) var(--ease-out);
    }
    button:active:not(:disabled) { transform: scale(0.985); }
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
    return html`
      <dl>
        <dt>Project</dt>
        <dd>${project.name}</dd>
        <dt>Selected RVA</dt>
        <dd>${rva ?? "No address selected"}</dd>
        <dt>Selection state</dt>
        <dd>${rva === null ? "No evidence anchor" : "Address anchor ready"}</dd>
      </dl>
    `;
  }

  override render(): TemplateResult {
    const canPrepare =
      this.projectState.project !== null &&
      this.projectState.selectedImageId !== null &&
      this.question.trim().length > 0 &&
      !this.preparing;
    return html`
      <div class="wrap">
        <header>
          <div>
            <h2>AI investigator</h2>
          </div>
          <span class="status" aria-label="AI provider not connected">Provider not connected</span>
        </header>
        <div class="grid">
          <section class="card" aria-labelledby="question-title">
            <h3 id="question-title">Ask about observed evidence</h3>
            <p>Questions are prepared against bounded RAVEL facts. A provider response will be shown only after it cites evidence ids and passes the validation gate.</p>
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
