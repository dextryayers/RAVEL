/**
 * Performance/security/reliability workspace (PLAN-1 PHASE-18).
 *
 * No score is fabricated in the browser. This surface shows the report
 * categories and their current collection state until backend reports arrive.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { uiStore } from "../stores/ui-store.js";

type HealthTab = "performance" | "security" | "reliability" | "matrix";

@customElement("ravel-engineering-health")
export class RavelEngineeringHealth extends LitElement {
  @state() private tab: HealthTab = "performance";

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
    .tabs {
      display: flex;
      gap: 6px;
      overflow-x: auto;
      border-bottom: 1px solid var(--border);
      padding-bottom: 8px;
    }
    .tab {
      min-height: 36px;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-1);
      color: var(--text-2);
      padding: 0 12px;
      cursor: pointer;
      font: 600 var(--fs-xs) var(--font-mono);
      white-space: nowrap;
    }
    .tab:hover, .tab.active { border-color: var(--accent-dim); background: var(--accent-wash); color: var(--text-1); }
    .tab:focus-visible { outline: var(--focus-ring); outline-offset: 2px; }
    .card {
      margin-top: var(--sp-4);
      border: 1px solid var(--border);
      border-radius: var(--r-dialog);
      background: var(--bg-1);
      padding: var(--sp-4);
    }
    .card p { margin: var(--sp-2) 0 0; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.55; }
    .grid {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: var(--sp-3);
      margin-top: var(--sp-4);
    }
    .metric {
      min-height: 116px;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-0);
      padding: var(--sp-3);
    }
    .metric-label { color: var(--text-3); font: var(--fs-xs) var(--font-mono); text-transform: uppercase; }
    .metric-value { margin-top: 12px; color: var(--text-2); font: 600 14px var(--font-mono); }
    .metric-note { margin-top: 8px; color: var(--text-3); font-size: var(--fs-xs); }
    .notice {
      border-left: 3px solid var(--accent);
      background: var(--accent-wash);
      padding: var(--sp-3);
    }
    .notice p { margin: 4px 0 0; }
    button.action {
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
    button.action:hover { border-color: var(--accent-dim); background: var(--accent-wash); }
    .matrix-row {
      display: grid;
      grid-template-columns: 180px 140px 1fr;
      gap: 12px;
      padding: 11px 0;
      border-top: 1px solid var(--border);
      font-size: var(--fs-sm);
    }
    .mono { font-family: var(--font-mono); }
    .muted { color: var(--text-2); }
    @media (max-width: 760px) {
      .wrap { padding: var(--sp-4); }
      header { display: block; }
      .badge { display: inline-block; margin-top: var(--sp-3); }
      .grid { grid-template-columns: 1fr; }
      .matrix-row { grid-template-columns: 1fr; gap: 4px; }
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

  private readonly tabs: HealthTab[] = ["performance", "security", "reliability", "matrix"];

  private onTabKeydown(event: KeyboardEvent, current: HealthTab): void {
    const index = this.tabs.indexOf(current);
    let next: HealthTab | null = null;
    if (event.key === "ArrowRight") {
      next = this.tabs[(index + 1) % this.tabs.length] ?? null;
    } else if (event.key === "ArrowLeft") {
      next = this.tabs[(index - 1 + this.tabs.length) % this.tabs.length] ?? null;
    } else if (event.key === "Home") {
      next = this.tabs[0] ?? null;
    } else if (event.key === "End") {
      next = this.tabs[this.tabs.length - 1] ?? null;
    }
    if (next === null) {
      return;
    }
    event.preventDefault();
    this.tab = next;
    void this.updateComplete.then(() => {
      this.shadowRoot
        ?.querySelector<HTMLButtonElement>(`[data-health-tab="${next}"]`)
        ?.focus();
    });
  }

  private collectReport(): void {
    uiStore.log(
      "engineering.health",
      "info",
      "Health report collection is unavailable: backend metrics bridge is not connected",
    );
  }

  private renderContent(): TemplateResult {
    if (this.tab === "matrix") {
      return html`
        <section class="card" id="health-panel" role="tabpanel" aria-labelledby=${`health-tab-${this.tab}`} tabindex="0">
          <h3>Platform and backend matrix</h3>
          <p>Only executed probes may become supported. Current cells remain unassessed until CI or a host probe records evidence.</p>
          ${["Linux · x86_64", "macOS · arm64", "Windows · x86_64"].map((cell) => html`
            <div class="matrix-row">
              <span class="mono">${cell}</span>
              <span>not assessed</span>
              <span class="muted">No verified execution record in this session</span>
            </div>
          `)}
        </section>
      `;
    }
    const metricMap: Record<Exclude<HealthTab, "matrix">, Array<[string, string, string]>> = {
      performance: [
        ["Disassembly p95", "unavailable", "Requires named benchmark samples"],
        ["IPC latency p95", "unavailable", "Requires desktop bridge measurements"],
        ["Graph render budget", "unavailable", "Requires large-project fixture"],
      ],
      security: [
        ["Plugin policy", "not assessed", "Requires audit probe input"],
        ["Sandbox posture", "not assessed", "Requires platform execution evidence"],
        ["Dependency review", "not assessed", "Requires CI audit artifact"],
      ],
      reliability: [
        ["Crash recovery", "not assessed", "Requires recovery drill"],
        ["SQLite corruption", "not assessed", "Requires fixture drill"],
        ["Boundary conformance", "not assessed", "Requires release matrix"],
      ],
    };
    return html`
      <section class="card">
        <div class="notice">
          <h3>${this.tab.slice(0, 1).toUpperCase() + this.tab.slice(1)} report</h3>
          <p>Current values are explicit collection states. No score, percentage, or pass claim is generated without evidence.</p>
        </div>
        <div class="grid">
          ${metricMap[this.tab].map(([label, value, note]) => html`
            <article class="metric">
              <div class="metric-label">${label}</div>
              <div class="metric-value">${value}</div>
              <div class="metric-note">${note}</div>
            </article>
          `)}
        </div>
        <button class="action" type="button" @click=${this.collectReport}>Collect verified report</button>
      </section>
    `;
  }

  override render(): TemplateResult {
    return html`
      <div class="wrap">
        <header>
          <div>
            <h2>Engineering health</h2>
          </div>
          <span class="badge">No host report loaded</span>
        </header>
        <nav class="tabs" role="tablist" aria-label="Engineering health reports">
          ${this.tabs.map((tab) => html`
            <button
              id=${`health-tab-${tab}`}
              data-health-tab=${tab}
              class="tab ${tab === this.tab ? "active" : ""}"
              type="button"
              role="tab"
              aria-controls="health-panel"
              aria-selected=${tab === this.tab ? "true" : "false"}
              tabindex=${tab === this.tab ? "0" : "-1"}
              @click=${() => { this.tab = tab; }}
              @keydown=${(event: KeyboardEvent) => this.onTabKeydown(event, tab)}
            >${tab}</button>
          `)}
        </nav>
        ${this.renderContent()}
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-engineering-health": RavelEngineeringHealth;
  }
}
