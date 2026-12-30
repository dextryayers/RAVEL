/**
 * Structural binary diff surface (PLAN-1 PHASE-16).
 *
 * Snapshots are built in Rust from each image's candidate functions over
 * bounded disassembly/detail pages; truncation is reported, never hidden.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { IpcError, ipc } from "../services/ipc-client.js";
import type { DiffReportDto } from "../contracts/dto.js";
import { uiStore } from "../stores/ui-store.js";

@customElement("ravel-diff-panel")
export class RavelDiffPanel extends LitElement {
  @state() private leftImage = "";
  @state() private rightImage = "";
  @state() private report: DiffReportDto | null = null;
  @state() private loading = false;
  @state() private errorMessage: string | null = null;

  static override styles = css`
    :host {
      display: block;
      height: 100%;
      min-width: 0;
      min-height: 0;
      overflow: auto;
      background: var(--bg-0);
      color: var(--text-1);
    }
    .wrap { padding: var(--sp-3); }
    header {
      display: flex;
      justify-content: space-between;
      align-items: flex-start;
      gap: var(--sp-4);
      margin-bottom: var(--sp-5);
    }
    h2, h3 { margin: 0; }
    h2 { font-size: var(--fs-title); }
    h3 { font-size: var(--fs-sm); font-weight: 600; }
    .badge {
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      color: var(--text-2);
      font: var(--fs-xs) var(--font-mono);
      padding: 6px 10px;
      white-space: nowrap;
    }
    .layout {
      display: grid;
      grid-template-columns: minmax(0, 1fr) 300px;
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
    .form {
      display: grid;
      grid-template-columns: 1fr 1fr auto;
      gap: var(--sp-3);
      align-items: end;
      margin-top: var(--sp-4);
    }
    label {
      display: grid;
      gap: 6px;
      color: var(--text-3);
      font: 600 var(--fs-xs) var(--font-mono);
      letter-spacing: .04em;
      text-transform: uppercase;
    }
    input {
      width: 100%;
      min-height: var(--control-h);
      box-sizing: border-box;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-0);
      color: var(--text-1);
      padding: 0 10px;
      font: var(--fs-sm) var(--font-mono);
    }
    input:focus-visible, button:focus-visible {
      outline: var(--focus-ring);
      outline-offset: 2px;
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
      white-space: nowrap;
    }
    button:hover:not(:disabled) { border-color: var(--accent-dim); background: var(--accent-wash); }
    button:disabled { cursor: not-allowed; opacity: .55; }
    .empty {
      display: grid;
      place-items: center;
      min-height: 250px;
      margin-top: var(--sp-4);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      color: var(--text-2);
      text-align: center;
      padding: var(--sp-5);
    }
    .empty strong { display: block; color: var(--text-1); }
    .empty p { max-width: 440px; }
    .notice {
      border-left: 3px solid var(--accent);
      background: var(--accent-wash);
      padding: var(--sp-3);
    }
    .notice p { margin: 4px 0 0; }
    .checks { margin: var(--sp-3) 0 0; padding: 0; list-style: none; }
    .checks li {
      display: flex;
      justify-content: space-between;
      gap: var(--sp-3);
      padding: 10px 0;
      border-top: 1px solid var(--border);
      color: var(--text-2);
      font-size: var(--fs-sm);
    }
    .checks li span:last-child { color: var(--text-3); font-family: var(--font-mono); }
    .caption { color: var(--text-3); font: var(--fs-xs) var(--font-mono); }
    .drows { margin: var(--sp-3) 0 0; padding: 0; list-style: none; }
    .drows li {
      display: flex;
      justify-content: space-between;
      gap: var(--sp-3);
      padding: 8px 0;
      border-top: 1px solid var(--border);
      color: var(--text-2);
      font-size: var(--fs-sm);
    }
    .drows .changes { color: var(--text-3); text-align: right; }
    @media (max-width: 800px) {
      .wrap { padding: var(--sp-4); }
      .layout { grid-template-columns: 1fr; }
      .form { grid-template-columns: 1fr; }
      header { display: block; }
      .badge { display: inline-block; margin-top: var(--sp-3); }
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

  private async requestDiff(): Promise<void> {
    const left = this.leftImage.trim();
    const right = this.rightImage.trim();
    if (left === "" || right === "" || left === right) {
      return;
    }
    this.loading = true;
    this.errorMessage = null;
    try {
      this.report = await ipc.imageDiff(left, right);
      uiStore.log(
        "binary.diff",
        "ok",
        `${this.report.functions.length} function rows compared (${this.report.algorithm})`,
      );
    } catch (error) {
      this.report = null;
      this.errorMessage = error instanceof IpcError
        ? error.api.message
        : error instanceof Error
          ? error.message
          : "The diff could not be prepared.";
      uiStore.log("binary.diff", "error", this.errorMessage);
    } finally {
      this.loading = false;
    }
  }

  private renderDiffResult(): TemplateResult {
    if (this.loading) {
      return html`<div class="empty" aria-live="polite"><div><strong>Preparing diff…</strong><p>Building snapshots from bounded disassembly pages.</p></div></div>`;
    }
    if (this.errorMessage !== null) {
      return html`<div class="empty" role="alert"><div><strong>Diff unavailable</strong><p>${this.errorMessage}</p></div></div>`;
    }
    if (this.report === null) {
      return html`
        <div class="empty" aria-live="polite">
          <div>
            <strong>Select two imported images</strong>
            <p>A result will appear here only after both image snapshots are loaded and the Rust diff service returns a verified report.</p>
          </div>
        </div>
      `;
    }
    const counts = new Map<string, number>();
    for (const row of this.report.functions) {
      counts.set(row.kind, (counts.get(row.kind) ?? 0) + 1);
    }
    const summary = [...counts.entries()].map(([kind, count]) => `${kind}: ${count}`).join(" · ");
    const shown = this.report.functions.slice(0, 200);
    return html`
      <section aria-labelledby="diff-result-title">
        <h3 id="diff-result-title">Comparison report</h3>
        <p>${summary || "no function rows"}</p>
        ${this.report.truncated
          ? html`<p class="caption" role="status">Source pages were truncated; this comparison is bounded, not complete.</p>`
          : ""}
        <ul class="drows">
          ${shown.map((row) => html`
            <li>
              <span class="mono">${row.left_entry_rva ?? "none"} → ${row.right_entry_rva ?? "none"}</span>
              <span>${row.kind} · ${row.similarity}</span>
              <span class="changes">${row.changes.join("; ") || "no normalized changes"}</span>
            </li>
          `)}
        </ul>
        ${this.report.functions.length > shown.length
          ? html`<p class="caption">Showing ${shown.length} of ${this.report.functions.length} rows.</p>`
          : ""}
      </section>
    `;
  }

  override render(): TemplateResult {
    const left = this.leftImage.trim();
    const right = this.rightImage.trim();
    const canPrepare = left !== "" && right !== "" && left !== right;
    const prepareHint = left === "" || right === ""
      ? "Enter both image IDs to prepare a diff."
      : left === right
        ? "Left and right must be different images."
        : "Ready to prepare a structural comparison from candidate-function snapshots.";
    return html`
      <div class="wrap">
        <header>
          <div>
            <h2>Binary diff</h2>
          </div>
          <span class="badge">${this.report !== null ? `${this.report.functions.length} function rows compared` : "No comparison loaded"}</span>
        </header>
        <div class="layout">
          <main class="card">
            <h3>Compare analysis snapshots</h3>
            <p>Function matching uses entry RVA first, then exact bounded fingerprints. CFG changes are reported as structural observations, never as semantic equivalence.</p>
            <form class="form" @submit=${(event: Event) => { event.preventDefault(); if (canPrepare) this.requestDiff(); }}>
              <label>Left image ID
                <input
                  aria-label="Left image ID"
                  placeholder="UUID or imported image id"
                  .value=${this.leftImage}
                  @input=${(event: Event) => { this.leftImage = (event.target as HTMLInputElement).value; }}
                />
              </label>
              <label>Right image ID
                <input
                  aria-label="Right image ID"
                  placeholder="UUID or imported image id"
                  .value=${this.rightImage}
                  @input=${(event: Event) => { this.rightImage = (event.target as HTMLInputElement).value; }}
                />
              </label>
              <button type="submit" ?disabled=${!canPrepare || this.loading} aria-describedby="diff-hint">${this.loading ? "Preparing…" : "Prepare diff"}</button>
            </form>
            <p class="caption" id="diff-hint" role="status">${prepareHint}</p>
            ${this.renderDiffResult()}
          </main>
          <aside>
            <section class="card notice">
              <h3>Evidence contract</h3>
              <p>Every row will retain source image IDs, entry RVAs, algorithm revision, and truncation state.</p>
            </section>
            <section class="card">
              <h3>Planned views</h3>
              <ul class="checks">
                <li><span>Function changes</span><span>${this.report !== null ? "loaded" : "pending"}</span></li>
                <li><span>CFG edge changes</span><span>${this.report !== null ? "loaded" : "pending"}</span></li>
                <li><span>Relocations</span><span>${this.report !== null ? "loaded" : "pending"}</span></li>
                <li><span>Semantic similarity</span><span>research-only</span></li>
              </ul>
              <p class="caption">No semantic score is fabricated before a corpus-backed implementation exists.</p>
            </section>
          </aside>
        </div>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-diff-panel": RavelDiffPanel;
  }
}
