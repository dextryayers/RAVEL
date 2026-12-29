/**
 * Evidence-first AI investigator host (PHASE-09).
 *
 * The panel intentionally does not fabricate provider status or answers. Until
 * the Tauri AI command is connected, it exposes the selected static evidence,
 * the disclosure contract, and a clear unavailable state.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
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
      max-width: 920px;
      margin: 0 auto;
      padding: var(--sp-6);
    }
    header {
      display: flex;
      align-items: flex-start;
      justify-content: space-between;
      gap: var(--sp-4);
      margin-bottom: var(--sp-6);
    }
    h2, h3 { margin: 0; }
    h2 { font-size: 18px; letter-spacing: -.01em; }
    h3 { font-size: 13px; }
    .eyebrow {
      margin: 0 0 var(--sp-2);
      color: var(--accent);
      font: 600 var(--fs-xs) var(--font-mono);
      letter-spacing: .08em;
      text-transform: uppercase;
    }
    .status {
      display: inline-flex;
      align-items: center;
      gap: 8px;
      border: 1px solid var(--border);
      border-radius: 999px;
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
      color: #fff;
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
    const canPrepare = this.projectState.project !== null && this.question.trim().length > 0;
    return html`
      <div class="wrap">
        <header>
          <div>
            <p class="eyebrow">Phase 09 · evidence workspace</p>
            <h2>AI investigator</h2>
          </div>
          <span class="status" aria-label="AI provider not connected">Provider not connected</span>
        </header>
        <div class="grid">
          <section class="card" aria-labelledby="question-title">
            <h3 id="question-title">Ask about observed evidence</h3>
            <p>Questions are prepared against bounded RAVEL facts. A provider response will be shown only after it cites evidence ids and passes the validation gate.</p>
            <label for="investigator-question">Question</label>
            <textarea
              id="investigator-question"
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
                @click=${() => uiStore.log("ai.investigator.prepare", "info", "Provider command is not connected in this build")}
              >Prepare investigation</button>
              <button type="button" @click=${this.handoffToAssembly}>Open evidence in Assembly</button>
            </div>
          </section>
          <aside>
            <section class="card" aria-labelledby="selection-title">
              <h3 id="selection-title">Evidence anchor</h3>
              ${this.renderSelection()}
            </section>
            <section class="card disclosure" aria-labelledby="disclosure-title" aria-live="polite">
              <strong id="disclosure-title">Honest availability</strong>
              <p>The AI provider command is not attached to this shell yet. No answer, confidence, address, or provider health is fabricated.</p>
            </section>
          </aside>
        </div>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-ai-panel": RavelAiPanel;
  }
}
