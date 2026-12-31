/**
 * Assembly workbench view (TASK-07.01.*).
 *
 * Rows come exclusively from the bounded disassembly DTO. The view keeps
 * selection in the workspace store so other views can follow the same RVA.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import "./code-editor.js";
import type { CodeEditorLine } from "./code-editor.js";
import {
  projectStore,
  type ProjectState,
} from "../stores/project-store.js";
import { ipc } from "../services/ipc-client.js";
import { uiStore } from "../stores/ui-store.js";
import { workspaceStore, type WorkspaceState } from "../stores/workspace-store.js";

@customElement("ravel-assembly-view")
export class RavelAssemblyView extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  @state() private running = false;
  @state() private analysisMode: "recursive" | "linear" = "recursive";
  @state() private gotoText = "";
  @state() private jobId: string | null = null;
  @state() private jobPercent = 0;
  @state() private jobMessage = "";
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
    .surface { flex: 1; min-height: 0; overflow: auto; font-family: var(--font-mono); font-size: var(--fs-editor); line-height: 1.7; }
    .notice { margin: var(--sp-4); padding: var(--sp-3); border: 1px solid var(--border); border-radius: var(--r-panel); color: var(--text-2); font-family: var(--font-ui); }
    .notice strong { display: block; margin-bottom: 4px; color: var(--text-1); }
    .editor-header {
      display: grid;
      grid-template-columns: 22px 88px 112px minmax(180px, 1fr) 120px 82px;
      position: sticky;
      top: 0;
      z-index: 1;
      min-height: 28px;
      align-items: center;
      padding: 0 var(--sp-3);
      color: var(--text-3);
      background: var(--bg-1);
      border-bottom: 1px solid var(--border);
      font-size: var(--fs-xs);
      text-transform: uppercase;
      letter-spacing: .06em;
    }
    .editor-host {
      height: calc(100% - 28px);
      min-height: 0;
    }
    .partial { padding: 6px var(--sp-3); color: var(--warn); background: rgb(229 161 61 / 8%); font: var(--fs-xs) var(--font-ui); }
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

    .entry-meta {
      color: var(--text-3);
      font-size: var(--fs-xs);
    }
    .mode-select {
      height: 28px;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      padding: 0 var(--sp-2);
      font-size: var(--fs-sm);
    }
    .goto-form {
      display: flex;
      gap: 6px;
      align-items: center;
    }
    .goto-form input {
      width: 118px;
      height: 28px;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      padding: 0 var(--sp-2);
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
    }
    .goto-form input:focus {
      border-color: var(--accent);
      outline: none;
      box-shadow: 0 0 0 3px var(--accent-wash);
    }
    .job-bar {
      width: 140px;
      height: 6px;
      border: 1px solid var(--border);
      border-radius: 3px;
      background: var(--bg-2);
      overflow: hidden;
      flex: none;
    }
    .job-bar span {
      display: block;
      height: 100%;
      background: var(--accent);
      transition: width var(--dur-normal) var(--ease-out);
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
      projectStore.subscribe((state) => { this.projectState = state; }),
      workspaceStore.subscribe((state) => { this.workspaceState = state; }),
    );
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    for (const unsubscribe of this.unsubscribes) unsubscribe();
    this.unsubscribes = [];
  }

  private onGoTo(event: Event): void {
    event.preventDefault();
    const text = this.gotoText.trim();
    if (text === "") return;
    const parsed = Number.parseInt(text.replace(/^0x/i, ""), 16);
    if (!Number.isFinite(parsed)) return;
    workspaceStore.selectAddress(`0x${parsed.toString(16)}`);
  }

  private async cancelJob(): Promise<void> {
    if (this.jobId === null) return;
    try {
      await ipc.cancelDisassemblyJob(this.jobId);
    } catch {
      // Polling loop observes the final state and finishes the run.
    }
  }

  private async runAnalysis(): Promise<void> {
    const imageId = this.projectState.selectedImageId;
    if (imageId === null || this.running) return;
    this.running = true;
    let jobId: string | null = null;
    try {
      jobId = await ipc.startDisassemblyJob(imageId, this.analysisMode);
    } catch {
      jobId = null;
    }
    if (jobId === null) {
      const result = await projectStore.disassemble(this.analysisMode, false);
      this.running = false;
      uiStore.log(
        "workspace.assembly",
        result.ok ? "ok" : "error",
        result.ok ? `${result.value.instruction_total} instructions loaded` : result.error.message,
      );
      return;
    }
    this.jobId = jobId;
    this.jobPercent = 0;
    this.jobMessage = "queued";
    for (let attempt = 0; attempt < 1200; attempt += 1) {
      await new Promise((resolve) => setTimeout(resolve, 250));
      let status;
      try {
        status = await ipc.disassemblyJobStatus(jobId);
      } catch {
        break;
      }
      this.jobPercent = status.percent;
      this.jobMessage = status.message;
      if (status.status === "done" || status.status === "cancelled" || status.status === "failed") {
        const finishedJobId = jobId;
        this.running = false;
        this.jobId = null;
        if (status.status === "failed") {
          uiStore.log("workspace.assembly", "error", status.message);
        } else {
          const dto = await ipc.disassemblyJobResult(finishedJobId).catch(() => null);
          if (dto !== null) {
            projectStore.applyDisassembly(dto);
          } else {
            await projectStore.disassemble(this.analysisMode, false);
          }
          uiStore.log(
            "workspace.assembly",
            status.status === "done" ? "ok" : "info",
            `${status.message} (${status.status})`,
          );
        }
        return;
      }
    }
    this.running = false;
    this.jobId = null;
  }

  private editorLines(instructions: NonNullable<ProjectState["disassembly"]>["instructions"]): CodeEditorLine[] {
    return instructions.map((instruction) => {
      const bookmark = workspaceStore.isBookmarked(instruction.rva);
      const operands = instruction.operands.length > 0 ? ` ${instruction.operands.join(", ")}` : "";
      const target = instruction.branch_target === undefined ? "" : ` → ${instruction.branch_target}`;
      return {
        rva: instruction.rva,
        bookmarked: bookmark,
        text: `${bookmark ? "●" : " "} ${instruction.rva.padEnd(12)} ${String(instruction.size).padStart(3)}b  ${instruction.mnemonic.padEnd(10)}${operands.padEnd(28)}  ${instruction.flow}${target}  [${instruction.confidence}]`,
      };
    });
  }

  override render(): TemplateResult {
    const disassembly = this.projectState.disassembly;
    const image = this.projectState.imageDetail?.image;
    const parseRva = (value: string | undefined | null): number | null => {
      if (value === undefined || value === null || value === "") return null;
      const parsed = value.toLowerCase().startsWith("0x")
        ? Number.parseInt(value, 16)
        : Number.NaN;
      return Number.isFinite(parsed) ? parsed : null;
    };
    let visible = disassembly?.instructions ?? [];
    let windowNote = "";
    if (disassembly !== null && visible.length > 0) {
      const selectedNum = parseRva(this.workspaceState.selectedRva);
      const entryNum = parseRva(image?.entry_rva);
      const anchor = selectedNum ?? entryNum;
      let start = 0;
      if (anchor !== null) {
        const idx = visible.findIndex((instruction) => {
          const value = parseRva(instruction.rva);
          return value !== null && value >= anchor;
        });
        if (idx > 0) {
          start = selectedNum !== null ? Math.max(0, idx - 8) : idx;
        }
      }
      visible = visible.slice(start, start + 400);
      if (start > 0) {
        windowNote = `window from ${visible[0]?.rva ?? ""} · ${visible.length} of ${disassembly.instructions.length} decoded`;
      }
    }
    const firstVisible = parseRva(visible[0]?.rva);
    const region =
      firstVisible === null
        ? undefined
        : (this.projectState.imageDetail?.regions ?? []).find((r) => {
            const start = parseRva(r.start_rva);
            const end = parseRva(r.end_rva);
            return start !== null && end !== null && firstVisible >= start && firstVisible < end;
          });
    const regionLabel =
      region !== undefined ? `region ${region.kind} (${region.source})` : "";
    return html`
      <div class="toolbar">
        <div class="title">Assembly <small>${image?.arch ?? "no image"}</small></div>
        ${image?.entry_rva !== undefined
          ? html`<span class="entry-meta mono">entry ${image.entry_rva}</span>
              <button
                type="button"
                @click=${() => workspaceStore.selectAddress(image.entry_rva as string)}
              >
                Go to entry
              </button>`
          : ""}
        ${disassembly !== null
          ? html`<span class="entry-meta mono">${disassembly.candidates.length} candidates</span>`
          : ""}
        ${windowNote !== ""
          ? html`<span class="entry-meta mono">${windowNote}</span>`
          : ""}
        ${regionLabel !== ""
          ? html`<span class="entry-meta mono">${regionLabel}</span>`
          : ""}
        <select
          class="mode-select"
          aria-label="Analysis mode"
          .value=${this.analysisMode}
          @change=${(e: Event) => {
            this.analysisMode = (e.target as HTMLSelectElement).value as
              | "recursive"
              | "linear";
          }}
        >
          <option value="recursive" ?selected=${this.analysisMode === "recursive"}>Recursive</option>
          <option value="linear" ?selected=${this.analysisMode === "linear"}>Linear sweep</option>
        </select>
        <form class="goto-form" @submit=${this.onGoTo}>
          <input
            type="text"
            placeholder="Go to RVA 0x..."
            aria-label="Go to RVA (hex)"
            .value=${this.gotoText}
            ?disabled=${image === undefined}
            @input=${(e: Event) => {
              this.gotoText = (e.target as HTMLInputElement).value;
            }}
          />
          <button type="submit" ?disabled=${image === undefined}>Go</button>
        </form>
        <span class="spacer"></span>
        <button type="button" ?disabled=${this.running || image === undefined} @click=${this.runAnalysis}>
          ${this.running ? "Analysing..." : "Run analysis"}
        </button>
        ${this.jobId !== null
          ? html`<span class="entry-meta mono">${this.jobMessage} (${this.jobPercent}%)</span>
              <div class="job-bar" role="progressbar" aria-valuenow=${this.jobPercent} aria-valuemin="0" aria-valuemax="100" aria-label="Analysis progress">
                <span style=${`width:${this.jobPercent}%`}></span>
              </div>
              <button type="button" @click=${() => void this.cancelJob()}>Cancel</button>`
          : ""}
      </div>
      ${disassembly?.truncated || disassembly?.instructions_truncated
        ? html`<div class="partial" role="status">Partial analysis: showing a bounded instruction window. Unresolved targets are kept explicit.</div>`
        : ""}
      <div class="surface" aria-label="Assembly instructions">
        <div class="editor-header" aria-hidden="true"><span></span><span>RVA</span><span>Encoding</span><span>Instruction</span><span>Flow</span><span>Confidence</span></div>
        ${disassembly === null
          ? html`<div class="notice"><strong>Assembly window is empty</strong>Select an image and run recursive analysis. The viewer will render only normalised instructions returned by the Rust core.</div>`
          : disassembly.instructions.length === 0
            ? html`<div class="notice"><strong>No instructions decoded</strong>The selected image has no reachable instruction rows in this run.</div>`
            : html`<div class="editor-host">
                <ravel-code-editor
                  .lines=${this.editorLines(visible)}
                  .selectedRva=${this.workspaceState.selectedRva}
                  @ravel:code-select=${(event: CustomEvent<{ rva: string }>) => workspaceStore.selectAddress(event.detail.rva)}
                ></ravel-code-editor>
              </div>`}
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-assembly-view": RavelAssemblyView;
  }
}
