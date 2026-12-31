/**
 * Pseudocode workbench view (PLAN-1 PHASE-09).
 *
 * Renders the experimental native decompiler for a known function
 * candidate of the selected image (disassemble → lift → decompile_native).
 * Unknown entries render an honest error; no pseudocode is fabricated.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { IpcError, ipc } from "../services/ipc-client.js";
import type { PseudocodeDto } from "../contracts/dto.js";
import { projectStore, type ProjectState } from "../stores/project-store.js";
import { uiStore } from "../stores/ui-store.js";
import { workspaceStore, type WorkspaceState } from "../stores/workspace-store.js";

@customElement("ravel-pseudocode-view")
export class RavelPseudocodeView extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  @state() private result: PseudocodeDto | null = null;
  @state() private loading = false;
  @state() private errorMessage: string | null = null;
  private unsubscribes: Array<() => void> = [];

  static override styles = css`
    :host { display: flex; flex-direction: column; min-width: 0; min-height: 0; height: 100%; background: var(--bg-0); color: var(--text-1); }
    .toolbar { display: flex; align-items: center; gap: var(--sp-2); min-height: 42px; padding: 0 var(--sp-3); border-bottom: 1px solid var(--border); background: var(--bg-1); }
    .title { font-weight: 650; }
    .spacer { flex: 1; }
    .badge { padding: 3px 8px; border: 1px solid var(--warn); border-radius: var(--r-control); color: var(--warn); font-size: var(--fs-xs); }
    .badge.ready { border-color: var(--ok); color: var(--ok); }
    .surface { flex: 1; min-height: 0; overflow: auto; padding: var(--sp-3); }
    .card { padding: var(--sp-3); border: 1px solid var(--border); border-radius: var(--r-panel); background: var(--bg-1); }
    h2 { margin: 0 0 var(--sp-2); font-size: var(--fs-title); }
    p { color: var(--text-2); line-height: 1.6; }
    pre.code { margin: 0; padding: var(--sp-3); border: 1px solid var(--border); border-radius: var(--r-panel); background: var(--bg-0); font-family: var(--font-mono); font-size: var(--fs-editor); line-height: 1.6; overflow: auto; white-space: pre; }
    .provenance { display: grid; grid-template-columns: 110px 1fr; gap: 6px var(--sp-4); margin-top: var(--sp-4); padding-top: var(--sp-4); border-top: 1px solid var(--border); font-size: var(--fs-sm); }
    dt { color: var(--text-3); } dd { margin: 0; font-family: var(--font-mono); overflow-wrap: anywhere; }
    .action { display: flex; gap: var(--sp-2); margin-top: var(--sp-4); }
    button { min-height: var(--control-h); padding: 0 var(--sp-3); border: 1px solid var(--border); border-radius: var(--r-control); background: var(--bg-2); color: var(--text-1); cursor: pointer; }
    button:hover:not(:disabled) { border-color: var(--accent); background: var(--accent-wash); }
    button:disabled { cursor: not-allowed; opacity: .55; }
    button:focus-visible { outline: var(--focus-ring); outline-offset: var(--focus-offset); }
    .selection { margin-top: var(--sp-4); font: var(--fs-xs) var(--font-mono); color: var(--accent-strong); }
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
    this.unsubscribes.push(
      projectStore.subscribe((state) => { this.projectState = state; }),
      workspaceStore.subscribe((state) => { this.workspaceState = state; }),
    );
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    for (const unsubscribe of this.unsubscribes) unsubscribe();
    this.unsubscribes = [];
  }

  private targetEntry(): string | null {
    const candidates = this.projectState.disassembly?.candidates ?? [];
    const selected = this.workspaceState.selectedRva?.toLowerCase();
    if (selected !== null && selected !== undefined) {
      const hit = candidates.find((c) => c.entry_rva.toLowerCase() === selected);
      if (hit !== undefined) {
        return hit.entry_rva;
      }
    }
    return candidates[0]?.entry_rva ?? null;
  }

  private async renderPseudocode(): Promise<void> {
    const imageId = this.projectState.selectedImageId;
    const entry = this.targetEntry();
    if (imageId === null || entry === null) {
      return;
    }
    this.loading = true;
    this.errorMessage = null;
    try {
      this.result = await ipc.imagePseudocode(imageId, entry);
      uiStore.log("decompiler.native", "ok", `pseudocode rendered for ${entry}`);
    } catch (error) {
      this.result = null;
      this.errorMessage = error instanceof IpcError
        ? error.api.message
        : error instanceof Error
          ? error.message
          : "Pseudocode could not be rendered.";
      uiStore.log("decompiler.native", "error", this.errorMessage);
    } finally {
      this.loading = false;
    }
  }

  private renderResult(): TemplateResult {
    if (this.loading) {
      return html`<article class="card" role="status"><h2>Rendering pseudocode…</h2><p>Lifting the selected candidate to IR and running the experimental native decompiler.</p></article>`;
    }
    if (this.errorMessage !== null) {
      return html`<article class="card" role="alert"><h2>Pseudocode unavailable</h2><p>${this.errorMessage}</p></article>`;
    }
    if (this.result === null) {
      return html`
        <article class="card">
          <h2>No pseudocode rendered yet</h2>
          <p>Render runs the experimental native decompiler over lifted IR for a known function candidate. Results are labelled experimental and carry provenance plus a source map.</p>
        </article>
      `;
    }
    const provenance = this.result.provenance;
    const inner = provenance["provenance"];
    const source = typeof inner === "object" && inner !== null && !Array.isArray(inner)
      && typeof (inner as Record<string, unknown>)["name"] === "string"
      ? String((inner as Record<string, unknown>)["name"])
      : "not reported";
    const displayText =
      this.result.text.length > 200_000
        ? `${this.result.text.slice(0, 200_000)}\n... truncated for display`
        : this.result.text;
    return html`
      <article class="card">
        <pre class="code" aria-label=${`Pseudocode for ${this.result.entry_rva}`}>${displayText}</pre>
        <dl class="provenance">
          <dt>Entry</dt><dd>${this.result.entry_rva}</dd>
          <dt>Backend</dt><dd>${source}</dd>
          <dt>Experimental</dt><dd>${this.result.experimental ? "yes. Native M-path, verify against assembly" : "no"}</dd>
          <dt>Source map</dt><dd>${this.result.source_map.length} entries</dd>
          <dt>Hypotheses</dt><dd>${this.result.types.length} type, ${this.result.variables.length} variable (experimental)</dd>
          ${this.result.diagnostics.map(
            (diagnostic) => html`<dt>Diagnostic</dt><dd>${diagnostic}</dd>`,
          )}
        </dl>
      </article>
    `;
  }

  override render(): TemplateResult {
    const image = this.projectState.imageDetail?.image;
    const entry = this.targetEntry();
    const canRender = this.projectState.selectedImageId !== null && entry !== null && !this.loading;
    return html`
      <div class="toolbar">
        <span class="title">Pseudocode</span>
        <span class="spacer"></span>
        <span class="badge ${this.result !== null ? "ready" : ""}">${this.result !== null ? "native · experimental" : "not rendered"}</span>
      </div>
      <div class="surface">
        ${this.renderResult()}
        <div class="action">
          <button
            type="button"
            ?disabled=${!canRender}
            aria-describedby="pseudo-hint"
            @click=${this.renderPseudocode}
          >${this.loading ? "Rendering…" : "Render pseudocode"}</button>
          <button type="button" @click=${() => workspaceStore.openView("assembly")}>Open assembly</button>
          ${this.projectState.disassembly !== null
            ? html`<button type="button" @click=${() => workspaceStore.openView("graph")}>Inspect CFG</button>`
            : ""}
        </div>
        <p id="pseudo-hint" role="status">
          ${this.projectState.selectedImageId === null
            ? "Select an imported image and run disassembly first."
            : entry === null
              ? "No function candidate is loaded; run disassembly in Assembly."
              : `Target entry: ${entry}`}
        </p>
        <dl class="provenance">
          <dt>Image</dt><dd>${image?.source_path ?? "none selected"}</dd>
          <dt>Selected RVA</dt><dd>${this.workspaceState.selectedRva ?? "none"}</dd>
        </dl>
        ${this.workspaceState.selectedRva !== null
          ? html`<div class="selection">selection: ${this.workspaceState.selectedRva}</div>`
          : ""}
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-pseudocode-view": RavelPseudocodeView;
  }
}
