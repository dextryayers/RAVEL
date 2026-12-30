/**
 * Dynamic-analysis centre (PLAN-1 PHASE-15).
 *
 * Controls remain unavailable until a real backend capability probe and
 * consent flow are connected. The UI exposes the safety contract first:
 * session posture, capability honesty, and exact approval state.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { uiStore } from "../stores/ui-store.js";

type CapabilityState = "supported" | "unavailable" | "not-assessed";
type RuntimeSurface = "registers" | "stack" | "threads" | "modules" | "breakpoints" | "memory" | "trace";

const SURFACES: readonly RuntimeSurface[] = [
  "registers",
  "stack",
  "threads",
  "modules",
  "breakpoints",
  "memory",
  "trace",
];

interface CapabilityRow {
  backend: string;
  platform: string;
  arch: string;
  capability: string;
  state: CapabilityState;
  reason: string;
}

@customElement("ravel-debugger-panel")
export class RavelDebuggerPanel extends LitElement {
  @state() private consentOpen = false;
  @state() private surface: RuntimeSurface = "registers";
  private consentTrigger: HTMLElement | null = null;
  private consentWasOpen = false;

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
    .state {
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      padding: 6px 10px;
      color: var(--text-2);
      font: var(--fs-xs) var(--font-mono);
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
    .matrix {
      margin-top: var(--sp-4);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      overflow: hidden;
    }
    .matrix-row {
      display: grid;
      grid-template-columns: 110px 84px 88px 1fr 120px;
      gap: 10px;
      align-items: center;
      min-height: 42px;
      padding: 0 12px;
      border-bottom: 1px solid var(--border);
      font-size: var(--fs-xs);
    }
    .matrix-row:last-child { border-bottom: 0; }
    .matrix-head {
      color: var(--text-3);
      background: var(--bg-2);
      font: 600 var(--fs-xs) var(--font-mono);
      text-transform: uppercase;
      letter-spacing: .05em;
    }
    .mono { font-family: var(--font-mono); }
    .reason { color: var(--text-2); }
    .pill {
      justify-self: start;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      padding: 3px 7px;
      color: var(--text-2);
      font: var(--fs-xs) var(--font-mono);
    }
    .pill.unavailable { color: var(--text-3); }
    .pill.not-assessed { color: var(--warn, #e2b45c); }
    .side-list { margin: var(--sp-3) 0 0; }
    .side-item {
      display: flex;
      justify-content: space-between;
      gap: var(--sp-3);
      padding: 10px 0;
      border-top: 1px solid var(--border);
      font-size: var(--fs-sm);
    }
    .side-item span:last-child { color: var(--text-2); text-align: right; }
    .surfaces { margin-top: var(--sp-4); }
    .surface-tabs {
      display: flex;
      gap: 6px;
      margin-top: var(--sp-3);
      overflow-x: auto;
      padding-bottom: 2px;
    }
    .surface-tab {
      min-height: 32px;
      margin: 0;
      padding: 0 10px;
      color: var(--text-2);
      font: var(--fs-xs) var(--font-mono);
      white-space: nowrap;
    }
    .surface-tab.active {
      border-color: var(--accent-dim);
      background: var(--accent-wash);
      color: var(--text-1);
    }
    .surface-empty {
      min-height: 120px;
      display: grid;
      place-items: center;
      margin-top: var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      color: var(--text-2);
      text-align: center;
      font-size: var(--fs-sm);
    }
    .notice {
      border-left: 3px solid var(--accent);
      background: var(--accent-wash);
      padding: var(--sp-3);
    }
    .notice p { margin: 4px 0 0; }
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
    button:hover { border-color: var(--accent-dim); background: var(--accent-wash); }
    .dialog-backdrop {
      position: fixed;
      inset: 0;
      display: grid;
      place-items: center;
      background: rgb(0 0 0 / 58%);
      padding: var(--sp-4);
      z-index: 10;
    }
    .dialog {
      width: min(520px, 100%);
      border: 1px solid var(--border-strong);
      border-radius: var(--r-dialog);
      background: var(--bg-1);
      padding: var(--sp-5);
      box-shadow: var(--shadow-dialog);
    }
    .dialog ul { margin: var(--sp-3) 0 0; padding-left: 20px; color: var(--text-2); }
    .dialog-actions { display: flex; gap: var(--sp-2); }
    @media (max-width: 820px) {
      .wrap { padding: var(--sp-4); }
      .layout { grid-template-columns: 1fr; }
      .matrix { overflow-x: auto; }
      .matrix-row { min-width: 540px; }
      header { display: block; }
      .state { display: inline-block; margin-top: var(--sp-3); }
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

  private readonly rows: CapabilityRow[] = [
    {
      backend: "GDB",
      platform: "Linux",
      arch: "x86_64",
      capability: "launch / registers",
      state: "not-assessed",
      reason: "Adapter bridge not connected",
    },
    {
      backend: "LLDB-DAP",
      platform: "macOS/Linux",
      arch: "multi",
      capability: "DAP session",
      state: "not-assessed",
      reason: "Capability probe required",
    },
    {
      backend: "Frida",
      platform: "cross",
      arch: "multi",
      capability: "trace / API monitor",
      state: "unavailable",
      reason: "No instrumentation adapter in this build",
    },
    {
      backend: "Windows-DAP",
      platform: "Windows",
      arch: "x86_64",
      capability: "debug session",
      state: "unavailable",
      reason: "Scope decision pending",
    },
  ];

  override updated(): void {
    if (this.consentOpen && !this.consentWasOpen) {
      this.shadowRoot
        ?.querySelector<HTMLButtonElement>("[data-consent-close]")
        ?.focus();
    }
    this.consentWasOpen = this.consentOpen;
  }

  private requestConsent(event: Event): void {
    this.consentTrigger = event.currentTarget instanceof HTMLElement
      ? event.currentTarget
      : null;
    this.consentOpen = true;
  }

  private closeConsent(): void {
    this.consentOpen = false;
    const trigger = this.consentTrigger;
    if (trigger !== null && trigger.isConnected) {
      trigger.focus();
    }
    this.consentTrigger = null;
  }

  private onSurfaceKeydown(event: KeyboardEvent, current: RuntimeSurface): void {
    const index = SURFACES.indexOf(current);
    let next: RuntimeSurface | null = null;
    if (event.key === "ArrowRight") {
      next = SURFACES[(index + 1) % SURFACES.length] ?? null;
    } else if (event.key === "ArrowLeft") {
      next = SURFACES[(index - 1 + SURFACES.length) % SURFACES.length] ?? null;
    } else if (event.key === "Home") {
      next = SURFACES[0] ?? null;
    } else if (event.key === "End") {
      next = SURFACES[SURFACES.length - 1] ?? null;
    }
    if (next === null) {
      return;
    }
    event.preventDefault();
    this.surface = next;
    void this.updateComplete.then(() => {
      this.shadowRoot
        ?.querySelector<HTMLButtonElement>(`[data-surface="${next}"]`)
        ?.focus();
    });
  }

  private recordUnavailable(): void {
    uiStore.log(
      "debugger.session",
      "info",
      "No debug session started: backend capability and consent bridge are unavailable",
    );
    this.closeConsent();
  }

  private surfaceTitle(): string {
    return this.surface.slice(0, 1).toUpperCase() + this.surface.slice(1);
  }

  override render(): TemplateResult {
    const surfaces: readonly RuntimeSurface[] = SURFACES;
    return html`
      <div class="wrap">
        <header>
          <div>
            <h2>Debugger centre</h2>
          </div>
          <span class="state">Session: idle · no process attached</span>
        </header>
        <div class="layout">
          <section class="card" aria-labelledby="matrix-title">
            <h3 id="matrix-title">Capability matrix</h3>
            <p>Only tested backend × platform × architecture combinations become available. Unassessed combinations never expose a launch control.</p>
            <div class="matrix" role="table" aria-label="Debugger capability matrix">
              <div class="matrix-row matrix-head" role="row">
                <span>Backend</span><span>Platform</span><span>Arch</span><span>Capability</span><span>Status</span>
              </div>
              ${this.rows.map((row) => html`
                <div class="matrix-row" role="row">
                  <span class="mono">${row.backend}</span>
                  <span>${row.platform}</span>
                  <span>${row.arch}</span>
                  <span class="reason" title=${row.reason}>${row.capability}</span>
                  <span class="pill ${row.state}">${row.state}</span>
                </div>
              `)}
            </div>
            <section class="surfaces" aria-labelledby="surface-title">
              <h3 id="surface-title">Runtime inspection</h3>
              <p>Views are session-backed. Empty means no verified runtime snapshot exists; it is not a failed or synthetic analysis result.</p>
              <div class="surface-tabs" role="tablist" aria-label="Runtime inspection views">
                ${surfaces.map((surface) => html`
                  <button
                    id=${`surface-tab-${surface}`}
                    data-surface=${surface}
                    class="surface-tab ${surface === this.surface ? "active" : ""}"
                    type="button"
                    role="tab"
                    aria-controls="surface-panel"
                    aria-selected=${surface === this.surface ? "true" : "false"}
                    tabindex=${surface === this.surface ? "0" : "-1"}
                    @click=${() => { this.surface = surface; }}
                    @keydown=${(event: KeyboardEvent) => this.onSurfaceKeydown(event, surface)}
                  >${surface}</button>
                `)}
              </div>
              <div
                id="surface-panel"
                class="surface-empty"
                role="tabpanel"
                aria-labelledby=${`surface-tab-${this.surface}`}
                tabindex="0"
              >
                <div>
                  <strong>${this.surfaceTitle()}</strong>
                  <div>No attached process or consented runtime snapshot.</div>
                </div>
              </div>
            </section>
          </section>
          <aside>
            <section class="card notice" aria-live="polite">
              <h3>Consent gate</h3>
              <p>Launch and attach stay blocked until target, privileges, network posture, session directory, and resource caps are approved together.</p>
              <button type="button" @click=${this.requestConsent}>Review session consent</button>
            </section>
            <section class="card">
              <h3>Runtime surfaces</h3>
              <div class="side-list">
                <div class="side-item"><span>Registers</span><span>Unavailable</span></div>
                <div class="side-item"><span>Stack / threads</span><span>Unavailable</span></div>
                <div class="side-item"><span>Memory snapshot</span><span>Consent required</span></div>
                <div class="side-item"><span>Trace evidence</span><span>Empty</span></div>
              </div>
            </section>
          </aside>
        </div>
        ${this.consentOpen ? html`
          <div class="dialog-backdrop" @click=${this.closeConsent}>
            <section class="dialog" role="dialog" aria-modal="true" aria-labelledby="consent-title" @click=${(event: Event) => event.stopPropagation()} @keydown=${(event: KeyboardEvent) => { if (event.key === "Escape") { event.preventDefault(); this.closeConsent(); } }}>
              <h3 id="consent-title">Dynamic session consent</h3>
              <p>There is no selected target or connected backend in this build, so this review cannot approve a launch.</p>
              <ul>
                <li>Privilege: unprivileged user only</li>
                <li>Network: disabled by default</li>
                <li>Filesystem: dedicated session directory + read-only target</li>
                <li>Memory, CPU time, and output: bounded</li>
              </ul>
              <div class="dialog-actions">
                <button type="button" data-consent-close @click=${this.recordUnavailable}>Close without launch</button>
              </div>
            </section>
          </div>
        ` : ""}
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-debugger-panel": RavelDebuggerPanel;
  }
}
