/**
 * Pseudocode workbench view (TASK-07.02.*).
 *
 * The service contract currently exposes adapter models but no interactive
 * decompile command. This component deliberately renders that capability
 * boundary instead of inventing pseudocode.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { projectStore, type ProjectState } from "../stores/project-store.js";
import { workspaceStore, type WorkspaceState } from "../stores/workspace-store.js";

@customElement("ravel-pseudocode-view")
export class RavelPseudocodeView extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  private unsubscribes: Array<() => void> = [];

  static override styles = css`
    :host { display: flex; flex-direction: column; min-width: 0; min-height: 0; height: 100%; background: var(--bg-0); color: var(--text-1); }
    .toolbar { display: flex; align-items: center; gap: var(--sp-2); min-height: 42px; padding: 0 var(--sp-3); border-bottom: 1px solid var(--border); background: var(--bg-1); }
    .title { font-weight: 650; }
    .spacer { flex: 1; }
    .badge { padding: 3px 8px; border: 1px solid var(--warn); border-radius: 10px; color: var(--warn); font-size: var(--fs-xs); }
    .surface { flex: 1; min-height: 0; overflow: auto; padding: var(--sp-6); }
    .card { max-width: 720px; margin: 0 auto; padding: var(--sp-6); border: 1px solid var(--border); border-radius: var(--r-panel); background: var(--bg-1); }
    h2 { margin: 0 0 var(--sp-2); font-size: 16px; }
    p { color: var(--text-2); line-height: 1.6; }
    .provenance { display: grid; grid-template-columns: 110px 1fr; gap: 6px var(--sp-4); margin-top: var(--sp-4); padding-top: var(--sp-4); border-top: 1px solid var(--border); font-size: var(--fs-sm); }
    dt { color: var(--text-3); } dd { margin: 0; font-family: var(--font-mono); overflow-wrap: anywhere; }
    .action { display: flex; gap: var(--sp-2); margin-top: var(--sp-4); }
    button { min-height: 32px; padding: 0 var(--sp-3); border: 1px solid var(--border); border-radius: var(--r-control); background: var(--bg-2); color: var(--text-1); cursor: pointer; }
    button:hover { border-color: var(--accent); background: var(--accent-wash); }
    button:focus-visible { outline: var(--focus-ring); outline-offset: var(--focus-offset); }
    .selection { margin-top: var(--sp-4); font: var(--fs-xs) var(--font-mono); color: var(--accent-strong); }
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

  override render(): TemplateResult {
    const image = this.projectState.imageDetail?.image;
    return html`
      <div class="toolbar">
        <span class="title">Pseudocode</span>
        <span class="spacer"></span>
        <span class="badge">backend unavailable</span>
      </div>
      <div class="surface">
        <article class="card" role="status">
          <h2>Decompiler result not loaded</h2>
          <p>
            RAVEL has the normalized Ghidra/Rizin backend contract, but this
            workspace does not yet expose a function-level decompile command.
            No pseudocode is fabricated. When the adapter service is wired,
            source-map links will follow the selected assembly address.
          </p>
          <dl class="provenance">
            <dt>Image</dt><dd>${image?.source_path ?? "none selected"}</dd>
            <dt>Selected RVA</dt><dd>${this.workspaceState.selectedRva ?? "—"}</dd>
            <dt>Expected source</dt><dd>decompiler-core / backend adapter</dd>
            <dt>Trust state</dt><dd>no result; no claim made</dd>
          </dl>
          <div class="action">
            <button type="button" @click=${() => workspaceStore.openView("assembly")}>Open assembly</button>
            ${this.projectState.disassembly !== null
              ? html`<button type="button" @click=${() => workspaceStore.openView("graph")}>Inspect CFG</button>`
              : ""}
          </div>
          ${this.workspaceState.selectedRva !== null
            ? html`<div class="selection">selection: ${this.workspaceState.selectedRva}</div>`
            : ""}
        </article>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-pseudocode-view": RavelPseudocodeView;
  }
}
