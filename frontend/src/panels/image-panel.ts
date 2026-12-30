/**
 * `ravel-image-panel` - centre host for the selected image (PHASE-02).
 *
 * Renders real backend detail ONLY: metadata, sections, first pages of
 * symbols/strings with truncation honesty. Disassembly section arrives
 * with the PHASE-03 services (same panel, below the metadata).
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import {
  projectStore,
  type ProjectState,
} from "../stores/project-store.js";
import { uiStore } from "../stores/ui-store.js";

function basename(path: string): string {
  const parts = path.split(/[\\/]/).filter((p) => p !== "");
  return parts[parts.length - 1] ?? path;
}

function permsText(perms: number): string {
  return `${perms & 1 ? "r" : "-"}${perms & 2 ? "w" : "-"}${perms & 4 ? "x" : "-"}`;
}

function sizeText(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KiB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}

@customElement("ravel-image-panel")
export class RavelImagePanel extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private disasmMode: "recursive" | "linear" = "recursive";
  @state() private thumb = false;

  private unsubscribe: (() => void) | null = null;

  static override styles = css`
    :host {
      display: flex;
      flex-direction: column;
      min-width: 0;
      min-height: 0;
      height: 100%;
      background: var(--bg-0);
      color: var(--text-1);
      overflow-y: auto;
    }
    .wrap {
      padding: var(--sp-3);
      width: 100%;
    }
    h1 {
      margin: 0;
      font-size: var(--fs-title);
      font-weight: 650;
      overflow-wrap: anywhere;
    }
    .path {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      color: var(--text-3);
      overflow-wrap: anywhere;
      margin-top: 2px;
    }
    h2 {
      margin: var(--sp-6) 0 var(--sp-2);
      font-size: var(--fs-ui);
      font-weight: 600;
    }
    .card {
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-1);
      padding: var(--sp-4);
    }
    dl {
      display: grid;
      grid-template-columns: 150px 1fr;
      gap: 5px var(--sp-4);
      margin: 0;
      font-size: var(--fs-sm);
    }
    dt {
      color: var(--text-3);
    }
    dd {
      margin: 0;
      overflow-wrap: anywhere;
    }
    .mono {
      font-family: var(--font-mono);
      font-variant-numeric: tabular-nums;
    }
    .table-wrap {
      overflow-x: auto;
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-1);
    }
    table {
      border-collapse: collapse;
      width: 100%;
      font-size: var(--fs-sm);
    }
    th,
    td {
      padding: 4px var(--sp-3);
      text-align: left;
      border-bottom: 1px solid var(--border);
      white-space: nowrap;
    }
    th {
      color: var(--text-3);
      font-weight: 600;
      font-size: var(--fs-xs);
      text-transform: uppercase;
      letter-spacing: 0.05em;
    }
    tr:last-child td {
      border-bottom: none;
    }
    .note {
      color: var(--text-2);
      font-size: var(--fs-sm);
      margin-top: var(--sp-2);
    }
    .empty {
      color: var(--text-3);
      font-size: var(--fs-sm);
      padding: var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
    }
    .badge {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      color: var(--text-2);
      border: 1px solid var(--border);
      border-radius: 8px;
      padding: 0 6px;
      margin-left: 6px;
    }
    .trunc {
      color: var(--text-3);
      font-size: var(--fs-xs);
      margin-top: var(--sp-2);
    }
    .string-text {
      max-width: 420px;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .controls {
      display: flex;
      align-items: center;
      gap: var(--sp-2);
      flex-wrap: wrap;
      margin-bottom: var(--sp-3);
    }
    .controls button {
      display: inline-flex;
      align-items: center;
      height: var(--control-h);
      padding: 0 var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      cursor: pointer;
    }
    .controls button:hover:not(:disabled) {
      border-color: var(--border-strong);
    }
    .controls button:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    .controls button:disabled {
      opacity: 0.45;
      cursor: not-allowed;
    }
    .controls button.primary {
      background: var(--accent);
      border-color: var(--accent);
      color: var(--on-accent);
      font-weight: 600;
    }
    .controls button[aria-pressed="true"] {
      border-color: var(--accent);
      color: var(--accent);
      font-weight: 600;
    }
    .controls button.primary[aria-pressed="true"] {
      color: var(--on-accent);
    }
    .check {
      display: inline-flex;
      align-items: center;
      gap: 6px;
      font-size: var(--fs-sm);
      color: var(--text-2);
      cursor: pointer;
    }
    .check input {
      accent-color: var(--accent);
      width: 15px;
      height: 15px;
      margin: 0;
    }
    .conf-low {
      color: var(--text-3);
      font-style: italic;
    }
    .insn-text {
      white-space: nowrap;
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
    this.unsubscribe = projectStore.subscribe((s) => {
      this.projectState = s;
    });
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.unsubscribe?.();
    this.unsubscribe = null;
  }

  private async onRunDisassemble(): Promise<void> {
    const result = await projectStore.disassemble(this.disasmMode, this.thumb);
    if (result.ok) {
      uiStore.log(
        "analysis.disassemble",
        "ok",
        `${result.value.mode}: ${result.value.instruction_total} instructions, ${result.value.candidates.length} candidates`,
      );
    } else {
      uiStore.log("analysis.disassemble", "error", result.error.message);
    }
  }

  private disassemblySection(arch: string | undefined): TemplateResult {
    const busy = this.projectState.disassembling;
    const result = this.projectState.disassembly;
    return html`
      <h2>Disassembly</h2>
      <div class="controls">
        <button
          type="button"
          aria-pressed=${this.disasmMode === "recursive" ? "true" : "false"}
          ?disabled=${busy}
          @click=${() => {
            this.disasmMode = "recursive";
          }}
        >
          Recursive
        </button>
        <button
          type="button"
          aria-pressed=${this.disasmMode === "linear" ? "true" : "false"}
          ?disabled=${busy}
          @click=${() => {
            this.disasmMode = "linear";
          }}
        >
          Linear sweep
        </button>
        ${arch === "arm"
          ? html`<label class="check">
              <input
                type="checkbox"
                .checked=${this.thumb}
                ?disabled=${busy}
                @change=${(e: Event) => {
                  this.thumb = (e.target as HTMLInputElement).checked;
                }}
              />
              Thumb mode
            </label>`
          : ""}
        <button
          type="button"
          class="primary"
          ?disabled=${busy}
          @click=${() => void this.onRunDisassemble()}
        >
          ${busy ? "Running…" : "Run disassembly"}
        </button>
      </div>
      ${result === null
        ? html`<div class="empty" role="status">
            ${busy
              ? "Disassembling…"
              : "Not run yet. Recursive traversal follows entry/symbols/calls; linear sweep desyncs on data by design (marked Low)."}
          </div>`
        : html`
            <p class="note" role="status">
              Run <span class="mono">${result.run_id.slice(0, 8)}…</span> ·
              ${result.mode} · ${result.instruction_total} instructions ·
              ${result.block_total} blocks · ${result.candidates.length}
              candidates · ${result.unresolved_indirect_count} unresolved
              indirect
              ${result.truncated
                ? "· TRUNCATED at instruction cap"
                : ""}
              ${result.instructions_truncated
                ? `· showing first ${result.instructions.length}`
                : ""}
            </p>
            <h3 style="margin:var(--sp-4) 0 var(--sp-2);font-size:var(--fs-ui)">
              Function candidates
            </h3>
            ${result.candidates.length === 0
              ? html`<div class="empty">No candidates passed the App. E.1 thresholds.</div>`
              : html`<div class="table-wrap">
                  <table aria-label="Function candidates">
                    <thead>
                      <tr><th>Entry</th><th>Name</th><th>Confidence</th><th>Evidence</th></tr>
                    </thead>
                    <tbody>
                      ${result.candidates.map(
                        (c) => html`<tr title=${c.rationale}>
                          <td class="mono">${c.entry_rva}</td>
                          <td class="mono">${c.name ?? "none"}</td>
                          <td>${c.confidence}</td>
                          <td class="mono" style="white-space:normal">${c.rationale}</td>
                        </tr>`,
                      )}
                    </tbody>
                  </table>
                </div>`}
            <h3 style="margin:var(--sp-4) 0 var(--sp-2);font-size:var(--fs-ui)">
              Instructions
            </h3>
            <div class="table-wrap">
              <table aria-label="Instructions">
                <thead>
                  <tr><th>RVA</th><th>Instruction</th><th>Flow</th><th>Conf</th></tr>
                </thead>
                <tbody>
                  ${result.instructions.map(
                    (i) => html`<tr>
                      <td class="mono">${i.rva}</td>
                      <td class="mono insn-text">
                        ${i.mnemonic}${i.operands.length > 0 ? " " + i.operands.join(", ") : ""}
                      </td>
                      <td>${i.flow}</td>
                      <td class=${i.confidence === "low" ? "conf-low" : ""}>${i.confidence}</td>
                    </tr>`,
                  )}
                </tbody>
              </table>
            </div>
          `}
    `;
  }

  override render(): TemplateResult {
    const detail = this.projectState.imageDetail;
    if (detail === null) {
      return html`<div class="wrap">
        <div class="empty">No image selected.</div>
      </div>`;
    }
    const img = detail.image;
    return html`
      <div class="wrap">
        <h1>${basename(img.source_path)}</h1>
        <div class="path">${img.source_path}</div>

        <h2>Metadata</h2>
        <div class="card">
          <dl>
            <dt>Format / arch</dt>
            <dd>${img.format}${img.arch !== undefined ? ` · ${img.arch}` : ""}</dd>
            <dt>Entry RVA</dt>
            <dd class="mono">${img.entry_rva ?? "none in this format"}</dd>
            <dt>Preferred base</dt>
            <dd class="mono">${img.preferred_base}</dd>
            <dt>Size</dt>
            <dd>${sizeText(img.size_bytes)}</dd>
            <dt>SHA-256</dt>
            <dd class="mono">${img.sha256}</dd>
            <dt>Counts</dt>
            <dd>
              ${img.sections_count} sections · ${img.symbols_count} symbols ·
              ${img.strings_count} strings
            </dd>
          </dl>
        </div>

        <h2>Sections</h2>
        ${detail.sections.length === 0
          ? html`<div class="empty">No sections recorded for this image.</div>`
          : html`<div class="table-wrap">
              <table aria-label="Sections">
                <thead>
                  <tr>
                    <th>Name</th><th>RVA</th><th>VSize</th><th>File</th><th>Perms</th><th>Kind</th>
                  </tr>
                </thead>
                <tbody>
                  ${detail.sections.map(
                    (s) => html`<tr>
                      <td class="mono">${s.name}</td>
                      <td class="mono">${s.rva}</td>
                      <td class="mono">${s.vsize}</td>
                      <td class="mono">${s.file_off} + ${s.file_size}</td>
                      <td class="mono" title=${s.executable ? "executable" : "not executable"}>${permsText(s.perms)}</td>
                      <td>${s.kind}</td>
                    </tr>`,
                  )}
                </tbody>
              </table>
            </div>`}

        <h2>Symbols</h2>
        ${detail.symbols.length === 0
          ? html`<div class="empty">No symbols recorded (stripped binaries expose imports only).</div>`
          : html`<div class="table-wrap">
              <table aria-label="Symbols">
                <thead>
                  <tr>
                    <th>Name</th><th>Binding</th><th>RVA</th><th>Confidence</th>
                  </tr>
                </thead>
                <tbody>
                  ${detail.symbols.map(
                    (s) => html`<tr title=${s.rationale}>
                      <td class="mono">${s.demangled ?? s.name}</td>
                      <td>${s.binding}<span class="badge">${s.kind}</span></td>
                      <td class="mono">${s.rva ?? "none"}</td>
                      <td>${s.confidence}</td>
                    </tr>`,
                  )}
                </tbody>
              </table>
            </div>
            ${detail.symbols_truncated
              ? html`<div class="trunc">
                  Showing first ${detail.symbols.length} of ${detail.symbols_total} symbols (paging/search lands in PHASE-04).
                </div>`
              : ""}`}

        <h2>Strings</h2>
        ${detail.strings.length === 0
          ? html`<div class="empty">No strings extracted (min length 4).</div>`
          : html`<div class="table-wrap">
              <table aria-label="Strings">
                <thead>
                  <tr><th>RVA</th><th>Text</th><th>Encoding</th><th>Entropy</th></tr>
                </thead>
                <tbody>
                  ${detail.strings.map(
                    (s) => html`<tr>
                      <td class="mono">${s.rva}</td>
                      <td class="mono string-text" title=${s.text}>${s.text}</td>
                      <td>${s.encoding}</td>
                      <td class="mono">${s.entropy.toFixed(2)}</td>
                    </tr>`,
                  )}
                </tbody>
              </table>
            </div>
            ${detail.strings_truncated
              ? html`<div class="trunc">
                  Showing first ${detail.strings.length} of ${detail.strings_total} strings (paging/search lands in PHASE-04).
                </div>`
              : ""}`}
        ${this.disassemblySection(img.arch)}
        <p class="note">
          Parsed and disassembled statically. Nothing was executed.
          Pseudocode/graph sync lands in PHASE-05…07.
        </p>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-image-panel": RavelImagePanel;
  }
}
