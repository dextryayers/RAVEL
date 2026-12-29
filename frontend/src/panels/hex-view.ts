/**
 * Hex workbench view (TASK-07.03.001).
 *
 * The Rust service has not exposed a byte-window endpoint yet, so this panel
 * provides the honest bounded-empty state and the address context that will
 * drive the future virtualized reader.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { projectStore, type ProjectState } from "../stores/project-store.js";
import { workspaceStore, type WorkspaceState } from "../stores/workspace-store.js";

@customElement("ravel-hex-view")
export class RavelHexView extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  private unsubscribes: Array<() => void> = [];

  static override styles = css`
    :host { display: flex; flex-direction: column; min-width: 0; min-height: 0; height: 100%; background: #0d0f13; color: var(--text-1); }
    .toolbar { display: flex; align-items: center; min-height: 42px; padding: 0 var(--sp-3); border-bottom: 1px solid var(--border); background: var(--bg-1); }
    .title { font-weight: 650; } .spacer { flex: 1; } .meta { color: var(--text-3); font: var(--fs-xs) var(--font-mono); }
    .surface { flex: 1; min-height: 0; overflow: auto; padding: var(--sp-6); }
    .empty { max-width: 620px; margin: 0 auto; padding: var(--sp-6); border: 1px dashed var(--border-strong); border-radius: var(--r-panel); background: var(--bg-1); }
    h2 { margin: 0 0 var(--sp-2); font-size: 16px; } p { color: var(--text-2); line-height: 1.6; }
    .address { display: grid; grid-template-columns: 110px 1fr; gap: 6px var(--sp-4); padding-top: var(--sp-4); margin-top: var(--sp-4); border-top: 1px solid var(--border); font: var(--fs-sm) var(--font-mono); }
    .address span:nth-child(odd) { color: var(--text-3); }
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
        <span class="title">Hex view</span>
        <span class="spacer"></span>
        <span class="meta">${image?.size_bytes ?? 0} bytes · virtual window pending</span>
      </div>
      <div class="surface">
        <section class="empty" role="status">
          <h2>Byte window unavailable</h2>
          <p>
            The project service currently protects source bytes behind the
            loader boundary and does not expose a range query. This view is
            intentionally empty rather than rendering guessed or stale bytes.
          </p>
          <div class="address">
            <span>Image</span><span>${image?.source_path ?? "none selected"}</span>
            <span>Selected RVA</span><span>${this.workspaceState.selectedRva ?? "—"}</span>
            <span>Next contract</span><span>image_bytes_window(rva, length)</span>
          </div>
        </section>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-hex-view": RavelHexView;
  }
}
