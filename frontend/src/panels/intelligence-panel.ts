/**
 * Evidence-backed binary intelligence surface (PLAN-1 PHASE-16).
 *
 * Indicators are deliberately presented as observations with limitations.
 * This panel never turns a static signal into a malware, packer, or algorithm
 * verdict.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { IpcError, ipc } from "../services/ipc-client.js";
import type { IntelligenceReportDto } from "../contracts/dto.js";
import { projectStore, type ProjectState } from "../stores/project-store.js";
import { uiStore } from "../stores/ui-store.js";

@customElement("ravel-intelligence-panel")
export class RavelIntelligencePanel extends LitElement {
  @state() private hasAttempted = false;
  @state() private report: IntelligenceReportDto | null = null;
  @state() private loading = false;
  @state() private errorMessage: string | null = null;
  @state() private projectState: ProjectState = projectStore.getState();
  private unsubscribes: Array<() => void> = [];

  override connectedCallback(): void {
    super.connectedCallback();
    this.unsubscribes.push(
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
    .banner {
      display: flex;
      align-items: flex-start;
      gap: var(--sp-3);
      border: 1px solid var(--accent-dim);
      border-radius: var(--r-control);
      background: var(--accent-wash);
      padding: var(--sp-3);
    }
    .mark {
      display: inline-grid;
      flex: 0 0 auto;
      width: 22px;
      height: 22px;
      place-items: center;
      border: 1px solid var(--accent);
      border-radius: 50%;
      color: var(--accent);
      font: 700 var(--fs-xs) var(--font-mono);
    }
    .banner strong { font-size: var(--fs-sm); }
    .banner p { margin: 3px 0 0; }
    button {
      min-height: var(--control-h);
      margin-top: var(--sp-4);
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
    .empty {
      display: grid;
      place-items: center;
      min-height: 220px;
      margin-top: var(--sp-4);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      color: var(--text-2);
      text-align: center;
      padding: var(--sp-5);
    }
    .empty strong { display: block; color: var(--text-1); }
    .empty p { max-width: 440px; }
    .taxonomy { margin-top: var(--sp-3); }
    .taxonomy div {
      display: flex;
      justify-content: space-between;
      gap: var(--sp-3);
      padding: 10px 0;
      border-top: 1px solid var(--border);
      font-size: var(--fs-sm);
    }
    .taxonomy span:last-child { color: var(--text-3); font-family: var(--font-mono); }
    .caption { color: var(--text-3); font: var(--fs-xs) var(--font-mono); }
    @media (max-width: 800px) {
      .wrap { padding: var(--sp-4); }
      .layout { grid-template-columns: 1fr; }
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

  private async prepareScan(): Promise<void> {
    const imageId = this.projectState.selectedImageId;
    if (imageId === null) {
      return;
    }
    this.hasAttempted = true;
    this.loading = true;
    this.errorMessage = null;
    try {
      this.report = await ipc.imageIntelligence(imageId);
      uiStore.log(
        "binary.intelligence",
        "ok",
        `${this.report.indicators.length} indicators (review required)`,
      );
    } catch (error) {
      this.report = null;
      this.errorMessage = error instanceof IpcError
        ? error.api.message
        : error instanceof Error
          ? error.message
          : "The indicator scan could not be prepared.";
      uiStore.log("binary.intelligence", "error", this.errorMessage);
    } finally {
      this.loading = false;
    }
  }

  private renderScanResult(): TemplateResult {
    if (this.loading) {
      return html`<div class="empty" aria-live="polite"><div><strong>Scanning…</strong><p>Evaluating bounded names, strings, mnemonics, and sampled section entropy.</p></div></div>`;
    }
    if (this.errorMessage !== null) {
      return html`<div class="empty" role="alert"><div><strong>Scan unavailable</strong><p>${this.errorMessage}</p></div></div>`;
    }
    if (this.report === null) {
      return html`
        <div class="empty" aria-live="polite">
          <div>
            <strong>${this.hasAttempted ? "No indicators to display" : "No indicators to display"}</strong>
            <p>Open an imported image to run bounded static indicators against real names, strings, sections, and instruction facts.</p>
          </div>
        </div>
      `;
    }
    const shown = this.report.indicators.slice(0, 200);
    return html`
      <section aria-labelledby="intel-result-title">
        <h3 id="intel-result-title">Indicators (${this.report.indicators.length})</h3>
        <p class="caption">${this.report.disclosure}</p>
        <ul class="taxonomy">
          ${shown.map((indicator) => html`
            <li>
              <strong>${indicator.label}</strong>
              <span>${indicator.kind} · ${indicator.confidence}</span>
              <div>${indicator.observation}</div>
              <div class="caption">Evidence: ${indicator.evidence.map((item) => item.locator).join(", ") || "none"}</div>
            </li>
          `)}
        </ul>
        ${this.report.indicators.length > shown.length
          ? html`<p class="caption">Showing ${shown.length} of ${this.report.indicators.length} indicators.</p>`
          : ""}
        ${this.report.limitations.length > 0
          ? html`<p class="caption" role="status">Limitations: ${this.report.limitations.join(" ")}</p>`
          : ""}
      </section>
    `;
  }

  override render(): TemplateResult {
    const hasImage = this.projectState.selectedImageId !== null;
    return html`
      <div class="wrap">
        <header>
          <div>
            <h2>Indicators & signatures</h2>
          </div>
          <span class="badge">${hasImage ? "Image context selected" : "No image context"}</span>
        </header>
        <div class="layout">
          <main class="card">
            <div class="banner" role="note">
              <span class="mark" aria-hidden="true">i</span>
              <div>
                <strong>Indicators are not verdicts</strong>
                <p>Static signals retain their locator, rationale, confidence band, and limitations. They require analyst review.</p>
              </div>
            </div>
            <button
              type="button"
              ?disabled=${!hasImage || this.loading}
              aria-describedby="intel-hint"
              @click=${this.prepareScan}
            >${this.loading ? "Scanning…" : "Prepare indicator scan"}</button>
            <p class="caption" id="intel-hint" role="status">${hasImage
              ? "Image selected. Runs a bounded scan over real facts; indicators always require analyst review."
              : "Select an imported image first; scanning stays unavailable without real image facts."}</p>
            ${this.renderScanResult()}
          </main>
          <aside>
            <section class="card">
              <h3>Finding taxonomy</h3>
              <div class="taxonomy">
                <div><span>Identification</span><span>unassessed</span></div>
                <div><span>Packer / entropy</span><span>unassessed</span></div>
                <div><span>Crypto-like patterns</span><span>unassessed</span></div>
                <div><span>Suspicious behaviour</span><span>unassessed</span></div>
                <div><span>Anti-analysis</span><span>unassessed</span></div>
                <div><span>Signature packs</span><span>not configured</span></div>
              </div>
            </section>
            <section class="card">
              <h3>Trust boundary</h3>
              <p>Imported rule packs are treated as untrusted declarative data. No arbitrary rule source is compiled or executed by the intelligence core.</p>
              <p class="caption">Confidence is qualitative; percentages require a named corpus.</p>
            </section>
          </aside>
        </div>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-intelligence-panel": RavelIntelligencePanel;
  }
}
