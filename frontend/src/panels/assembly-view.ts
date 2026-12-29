/**
 * Assembly workbench view (TASK-07.01.*).
 *
 * Rows come exclusively from the bounded disassembly DTO. The view keeps
 * selection in the workspace store so other views can follow the same RVA.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import {
  projectStore,
  type ProjectState,
} from "../stores/project-store.js";
import { uiStore } from "../stores/ui-store.js";
import { workspaceStore, type WorkspaceState } from "../stores/workspace-store.js";

@customElement("ravel-assembly-view")
export class RavelAssemblyView extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  @state() private running = false;
  private unsubscribes: Array<() => void> = [];

  static override styles = css`
    :host { display: flex; flex-direction: column; min-width: 0; min-height: 0; height: 100%; background: var(--editor-bg, var(--bg-0)); color: var(--text-1); }
    .toolbar { display: flex; align-items: center; gap: var(--sp-2); min-height: 42px; padding: 0 var(--sp-3); border-bottom: 1px solid var(--border); background: var(--bg-1); }
    .title { display: flex; align-items: center; gap: var(--sp-2); font-weight: 650; }
    .title small { color: var(--text-3); font: var(--fs-xs) var(--font-mono); font-weight: 400; }
    .spacer { flex: 1; }
    button { height: 28px; padding: 0 var(--sp-3); border: 1px solid var(--border); border-radius: var(--r-control); background: var(--bg-2); color: var(--text-1); cursor: pointer; }
    button:hover:not(:disabled) { border-color: var(--accent); background: var(--accent-wash); }
    button:focus-visible { outline: var(--focus-ring); outline-offset: var(--focus-offset); }
    button:disabled { opacity: .5; cursor: not-allowed; }
    .surface { flex: 1; min-height: 0; overflow: auto; font: 12px/1.7 var(--font-mono); }
    .notice { margin: var(--sp-4); padding: var(--sp-3); border: 1px dashed var(--border-strong); border-radius: var(--r-panel); color: var(--text-2); font-family: var(--font-ui); }
    .notice strong { display: block; margin-bottom: 4px; color: var(--text-1); }
    .row { display: grid; grid-template-columns: 22px 88px 112px minmax(180px, 1fr) 120px 82px; align-items: baseline; min-height: 30px; padding: 2px var(--sp-3); border-bottom: 1px solid rgb(255 255 255 / 3%); cursor: pointer; }
    .row:hover { background: var(--accent-wash); }
    .row[aria-current="true"] { background: var(--accent-wash); box-shadow: inset 2px 0 var(--accent); }
    .addr { color: var(--ed-addr); }
    .bytes { color: var(--ed-bytes); }
    .instruction { color: var(--ed-instr); white-space: nowrap; }
    .instruction .mnemonic { color: var(--accent-strong); }
    .flow { color: var(--text-2); }
    .confidence { color: var(--ok); text-align: right; }
    .confidence.low { color: var(--text-3); }
    .bookmark {
      width: 20px;
      height: 24px;
      padding: 0;
      border: 0;
      background: transparent;
      color: var(--text-3);
      cursor: pointer;
      font-size: 13px;
    }
    .bookmark[aria-pressed="true"] { color: var(--warn); }
    .bookmark:hover { color: var(--accent-strong); }
    .bookmark:focus-visible { outline: var(--focus-ring); outline-offset: -1px; }
    .header { position: sticky; top: 0; z-index: 1; color: var(--text-3); background: var(--bg-1); font-size: var(--fs-xs); text-transform: uppercase; letter-spacing: .06em; cursor: default; }
    .header:hover { background: var(--bg-1); }
    .partial { padding: 6px var(--sp-3); color: var(--warn); background: rgb(229 161 61 / 8%); font: var(--fs-xs) var(--font-ui); }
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

  private async runAnalysis(): Promise<void> {
    if (this.projectState.selectedImageId === null) return;
    this.running = true;
    const result = await projectStore.disassemble("recursive", false);
    this.running = false;
    uiStore.log(
      "workspace.assembly",
      result.ok ? "ok" : "error",
      result.ok ? `${result.value.instruction_total} instructions loaded` : result.error.message,
    );
  }

  private row(
    instruction: NonNullable<ProjectState["disassembly"]>["instructions"][number],
  ): TemplateResult {
    const selected = this.workspaceState.selectedRva === instruction.rva;
    const bookmarked = workspaceStore.isBookmarked(instruction.rva);
    return html`
      <div
        class="row"
        role="option"
        aria-current=${selected ? "true" : "false"}
        @click=${() => workspaceStore.selectAddress(instruction.rva)}
        @dblclick=${() => workspaceStore.openView("pseudocode")}
      >
        <button
          class="bookmark"
          type="button"
          aria-label=${bookmarked ? `Remove bookmark at ${instruction.rva}` : `Bookmark ${instruction.rva}`}
          aria-pressed=${bookmarked ? "true" : "false"}
          @click=${(event: Event) => {
            event.stopPropagation();
            workspaceStore.toggleBookmark(instruction.rva, `${instruction.mnemonic} at ${instruction.rva}`);
          }}
        >${bookmarked ? "●" : "○"}</button>
        <span class="addr">${instruction.rva}</span>
        <span class="bytes">${instruction.size} bytes</span>
        <span class="instruction"><span class="mnemonic">${instruction.mnemonic}</span>${instruction.operands.length > 0 ? `  ${instruction.operands.join(", ")}` : ""}</span>
        <span class="flow">${instruction.flow}${instruction.branch_target !== undefined ? ` → ${instruction.branch_target}` : ""}</span>
        <span class="confidence ${instruction.confidence === "low" ? "low" : ""}">${instruction.confidence}</span>
      </div>
    `;
  }

  override render(): TemplateResult {
    const disassembly = this.projectState.disassembly;
    const image = this.projectState.imageDetail?.image;
    return html`
      <div class="toolbar">
        <div class="title">Assembly <small>${image?.arch ?? "no image"}</small></div>
        <span class="spacer"></span>
        <button type="button" ?disabled=${this.running || image === undefined} @click=${this.runAnalysis}>
          ${this.running ? "Analysing…" : "Run analysis"}
        </button>
      </div>
      ${disassembly?.truncated || disassembly?.instructions_truncated
        ? html`<div class="partial" role="status">Partial analysis: showing a bounded instruction window. Unresolved targets are kept explicit.</div>`
        : ""}
      <div class="surface" role="listbox" aria-label="Assembly instructions">
        <div class="row header" aria-hidden="true"><span></span><span>RVA</span><span>Encoding</span><span>Instruction</span><span>Flow</span><span>Confidence</span></div>
        ${disassembly === null
          ? html`<div class="notice"><strong>Assembly window is empty</strong>Select an image and run recursive analysis. The viewer will render only normalised instructions returned by the Rust core.</div>`
          : disassembly.instructions.length === 0
            ? html`<div class="notice"><strong>No instructions decoded</strong>The selected image has no reachable instruction rows in this run.</div>`
            : disassembly.instructions.map((instruction) => this.row(instruction))}
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-assembly-view": RavelAssemblyView;
  }
}
