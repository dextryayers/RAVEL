/**
 * Hex workbench view (TASK-07.03.001, PLAN-1 PHASE-11.03).
 *
 * Renders one bounded 4 KiB byte window at a time from the Rust
 * `image_bytes_window` endpoint (RVA translated through the section table).
 * Never loads a whole file into the WebView; truncated windows disclose.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import type {
  ApiError,
  ImageBytesWindowDto,
} from "../contracts/dto.js";
import { IpcError, ipc } from "../services/ipc-client.js";
import { projectStore, type ProjectState } from "../stores/project-store.js";
import {
  workspaceStore,
  type WorkspaceState,
} from "../stores/workspace-store.js";
import { uiStore } from "../stores/ui-store.js";

const WINDOW_BYTES = 4096;
const ROW_BYTES = 16;

function toError(error: unknown): ApiError {
  if (error instanceof IpcError) return error.api;
  return {
    code: "INTERNAL",
    message: error instanceof Error ? error.message : "Byte window could not be loaded.",
    retryable: false,
    hint: "Select an image and retry, or choose a different RVA.",
  };
}

function parseRva(value: string | null | undefined): number | null {
  if (value === null || value === undefined) return null;
  const parsed = Number.parseInt(value.trim().replace(/^0x/i, ""), 16);
  return Number.isFinite(parsed) && parsed >= 0 ? parsed : null;
}

function formatRva(value: number): string {
  return `0x${value.toString(16)}`;
}

function hexByte(byte: number): string {
  return byte.toString(16).padStart(2, "0");
}

function asciiByte(byte: number): string {
  return byte >= 0x20 && byte <= 0x7e ? String.fromCharCode(byte) : "·";
}

@customElement("ravel-hex-view")
export class RavelHexView extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  @state() private window: ImageBytesWindowDto | null = null;
  @state() private windowRva: number | null = null;
  @state() private loading = false;
  @state() private error: ApiError | null = null;

  private unsubscribes: Array<() => void> = [];
  private loadKey = "";

  static override styles = css`
    :host {
      display: flex;
      flex-direction: column;
      min-width: 0;
      min-height: 0;
      height: 100%;
      background: var(--bg-0);
      color: var(--text-1);
    }
    .toolbar {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: var(--sp-2);
      min-height: 42px;
      padding: var(--sp-2) var(--sp-3);
      border-bottom: 1px solid var(--border);
      background: var(--bg-1);
    }
    .title { font-weight: 650; }
    .spacer { flex: 1; }
    .meta { color: var(--text-3); font: var(--fs-xs) var(--font-mono); }
    .surface { flex: 1; min-height: 0; overflow: auto; padding: var(--sp-4); }
    .empty, .state-card {
      margin: var(--sp-3);
      padding: var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-1);
    }
    .state-card { border-style: solid; border-left: 3px solid var(--err); }
    h2 { margin: 0 0 var(--sp-2); font-size: var(--fs-title); }
    p { color: var(--text-2); line-height: 1.6; }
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
    button:focus-visible { outline: var(--focus-ring); outline-offset: 2px; }
    button:disabled { cursor: not-allowed; opacity: .55; }
    .rows { font: var(--fs-sm) var(--font-mono); font-variant-numeric: tabular-nums; }
    .row {
      display: grid;
      grid-template-columns: 88px minmax(0, 1fr) minmax(0, 1fr);
      gap: var(--sp-4);
      padding: 2px var(--sp-2);
      border-radius: var(--r-control);
      white-space: nowrap;
    }
    .row:hover { background: var(--bg-1); }
    .row.selected { background: var(--accent-wash); outline: 1px solid var(--accent-dim); }
    .addr { color: var(--text-3); }
    .hex { color: var(--text-1); letter-spacing: .02em; }
    .ascii { color: var(--text-2); }
    @media (max-width: 760px) {
      .row { grid-template-columns: 76px minmax(0, 1fr); }
      .ascii { display: none; }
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
    this.unsubscribes.push(
      projectStore.subscribe((state) => {
        this.projectState = state;
        void this.maybeLoad();
      }),
      workspaceStore.subscribe((state) => {
        this.workspaceState = state;
        void this.maybeLoad();
      }),
    );
    void this.maybeLoad();
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    for (const unsubscribe of this.unsubscribes) unsubscribe();
    this.unsubscribes = [];
  }

  private targetRva(): number | null {
    if (this.windowRva !== null) return this.windowRva;
    const selected = parseRva(this.workspaceState.selectedRva);
    if (selected !== null) return selected;
    const sections = this.projectState.imageDetail?.sections ?? [];
    for (const section of sections) {
      if (section.file_size > 0) {
        return parseRva(section.rva);
      }
    }
    return 0;
  }

  private async maybeLoad(): Promise<void> {
    const image = this.projectState.imageDetail?.image;
    if (image === undefined) {
      this.window = null;
      this.error = null;
      this.loadKey = "";
      return;
    }
    const rva = this.targetRva();
    if (rva === null) return;
    const key = `${image.id}|${rva}`;
    if (key === this.loadKey || this.loading) return;
    this.loadKey = key;
    this.loading = true;
    this.error = null;
    try {
      const win = await ipc.imageBytesWindow({
        image_id: image.id,
        rva: formatRva(rva),
        length: WINDOW_BYTES,
      });
      this.window = win;
      this.windowRva = rva;
      uiStore.log(
        "hex.window",
        "ok",
        `byte window ${win.rva} +${win.bytes.length}B${win.truncated ? " (truncated)" : ""}`,
      );
    } catch (error) {
      this.window = null;
      this.error = toError(error);
      uiStore.log("hex.window", "error", this.error.message);
    } finally {
      this.loading = false;
    }
  }

  private stepWindow(delta: number): void {
    const current = this.windowRva ?? parseRva(this.window?.rva) ?? 0;
    const next = Math.max(0, current + delta);
    this.windowRva = next;
    this.loadKey = "";
    void this.maybeLoad();
  }

  private goToSelection(): void {
    const selected = parseRva(this.workspaceState.selectedRva);
    if (selected === null) return;
    this.windowRva = selected;
    this.loadKey = "";
    void this.maybeLoad();
  }

  private renderRows(): TemplateResult[] {
    const win = this.window;
    if (win === null) return [];
    const selected = parseRva(this.workspaceState.selectedRva);
    const base = parseRva(win.rva) ?? 0;
    const rows: TemplateResult[] = [];
    for (let offset = 0; offset < win.bytes.length; offset += ROW_BYTES) {
      const chunk = win.bytes.slice(offset, offset + ROW_BYTES);
      const rowRva = base + offset;
      const isSelected =
        selected !== null && selected >= rowRva && selected < rowRva + ROW_BYTES;
      rows.push(html`
        <div class="row ${isSelected ? "selected" : ""}">
          <span class="addr">${formatRva(rowRva)}</span>
          <span class="hex">${chunk.map(hexByte).join(" ")}</span>
          <span class="ascii">${chunk.map(asciiByte).join("")}</span>
        </div>
      `);
    }
    return rows;
  }

  private renderSurface(): TemplateResult {
    const image = this.projectState.imageDetail?.image;
    if (image === undefined) {
      return html`
        <section class="empty" role="status">
          <h2>No image selected</h2>
          <p>Select an imported image in the project panel; its bounded byte window will render here.</p>
        </section>
      `;
    }
    if (this.error !== null) {
      return html`
        <section class="state-card" role="alert">
          <h2>Byte window unavailable</h2>
          <p>${this.error.message}</p>
          ${this.error.hint !== undefined ? html`<p>${this.error.hint}</p>` : ""}
          <button type="button" @click=${() => void this.maybeLoad()}>Retry</button>
        </section>
      `;
    }
    if (this.loading && this.window === null) {
      return html`<section class="empty" role="status"><h2>Loading byte window…</h2></section>`;
    }
    if (this.window === null) {
      return html`<section class="empty" role="status"><h2>No bytes in this window</h2></section>`;
    }
    return html`<div class="rows" role="table" aria-label="Hex byte window">${this.renderRows()}</div>`;
  }

  override render(): TemplateResult {
    const image = this.projectState.imageDetail?.image;
    const win = this.window;
    const atStart = win === null || (parseRva(win.rva) ?? 0) <= 0;
    const atEnd = win === null || (win.truncated && win.bytes.length < WINDOW_BYTES);
    const winStart = win === null ? null : parseRva(win.rva);
    const region =
      winStart === null
        ? undefined
        : (this.projectState.imageDetail?.regions ?? []).find((r) => {
            const start = parseRva(r.start_rva);
            const end = parseRva(r.end_rva);
            return start !== null && end !== null && winStart >= start && winStart < end;
          });
    const regionText =
      region !== undefined ? ` · region ${region.kind} (${region.source})` : "";
    return html`
      <div class="toolbar">
        <span class="title">Hex view</span>
        <button
          type="button"
          ?disabled=${atStart || this.loading}
          aria-label="Previous byte window"
          @click=${() => this.stepWindow(-WINDOW_BYTES)}
        >
          ← Window
        </button>
        <button
          type="button"
          ?disabled=${atEnd || this.loading}
          aria-label="Next byte window"
          @click=${() => this.stepWindow(WINDOW_BYTES)}
        >
          Window →
        </button>
        <button
          type="button"
          ?disabled=${this.workspaceState.selectedRva === null || this.loading}
          @click=${this.goToSelection}
        >
          Go to selection
        </button>
        <span class="spacer"></span>
        <span class="meta">
          ${image?.size_bytes ?? 0} bytes${regionText}
          ${win !== null
            ? ` · window ${win.rva} +${win.bytes.length}B${win.truncated ? " (truncated)" : ""}`
            : this.loading
              ? " · loading…"
              : ""}
        </span>
      </div>
      <div class="surface" aria-busy=${this.loading ? "true" : "false"}>
        ${this.renderSurface()}
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-hex-view": RavelHexView;
  }
}
