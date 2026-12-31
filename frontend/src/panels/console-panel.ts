/**
 * `ravel-console-panel` - bottom session log (PLAN §33 console/tasks host).
 *
 * Shows the bounded session log from `ui-store`: real outcomes of commands
 * the analyst issued in this session (no fabricated system telemetry).
 * PHASE-06 wires analysis/task progress here as those services exist.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { uiStore, type LogLine, type UiState } from "../stores/ui-store.js";

@customElement("ravel-console-panel")
export class RavelConsolePanel extends LitElement {
  @state() private uiState: UiState = uiStore.getState();

  private unsubscribe: (() => void) | null = null;
  private lastLineCount = -1;

  static override styles = css`
    :host {
      display: flex;
      flex-direction: column;
      height: 100%;
      min-height: 0;
      background: var(--bg-1);
      color: var(--text-1);
      border-top: 1px solid var(--border);
    }
    header {
      display: flex;
      align-items: center;
      gap: var(--sp-2);
      padding: 0 var(--sp-3);
      height: var(--control-h);
      border-bottom: 1px solid var(--border);
      font-size: var(--fs-xs);
      font-weight: 700;
      letter-spacing: 0.08em;
      text-transform: uppercase;
      color: var(--text-2);
      flex: none;
    }
    header .count {
      font-weight: 400;
      letter-spacing: 0;
      text-transform: none;
      color: var(--text-3);
    }
    .header-mark {
      width: 8px;
      height: 8px;
      flex: none;
      border-radius: 2px;
      background: var(--accent);
    }
    header .spacer {
      flex: 1;
    }
    button {
      height: 24px;
      padding: 0 var(--sp-2);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      font-size: var(--fs-xs);
      cursor: pointer;
      transition:
        transform var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out);
    }
    button:hover:not(:disabled) {
      transform: translateY(-1px);
      border-color: var(--border-strong);
      background: var(--bg-3);
    }
    button:active:not(:disabled) { transform: translateY(0); }
    button:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    button:disabled {
      opacity: 0.45;
      cursor: not-allowed;
    }
    .log {
      flex: 1;
      min-height: 0;
      overflow-y: auto;
      padding: var(--sp-2) var(--sp-3);
      font-size: var(--fs-sm);
      scroll-behavior: smooth;
    }
    @media (prefers-reduced-motion: reduce) {
      .log { scroll-behavior: auto; }
    }
    .line {
      display: flex;
      gap: var(--sp-3);
      align-items: baseline;
      padding: 2px 6px;
      margin: 0 -6px;
      border-radius: 6px;
      transition: background var(--dur-fast) var(--ease-out);
    }
    .line:hover { background: var(--hover-bg); }
    .time {
      font-family: var(--font-mono);
      font-variant-numeric: tabular-nums;
      color: var(--text-3);
      font-size: var(--fs-xs);
      flex: none;
    }
    .action {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      flex: none;
      min-width: 130px;
    }
    .outcome {
      font-size: var(--fs-xs);
      font-weight: 700;
      letter-spacing: 0.05em;
      flex: none;
      min-width: 34px;
    }
    .outcome.ok {
      color: var(--ok);
    }
    .outcome.error {
      color: var(--err);
    }
    .outcome.info {
      color: var(--info);
    }
    .detail {
      color: var(--text-2);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .empty {
      color: var(--text-3);
      font-size: var(--fs-sm);
      padding: var(--sp-2) 0;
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
    this.unsubscribe = uiStore.subscribe((s) => {
      this.uiState = s;
    });
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.unsubscribe?.();
    this.unsubscribe = null;
  }

  override updated(): void {
    const count = this.uiState.logLines.length;
    if (count === this.lastLineCount) return;
    this.lastLineCount = count;
    const logEl = this.renderRoot.querySelector<HTMLElement>(".log");
    if (logEl !== null) {
      logEl.scrollTop = logEl.scrollHeight;
    }
  }

  private lineView(line: LogLine): TemplateResult {
    const time = new Date(line.atMs).toLocaleTimeString([], {
      hour12: false,
    });
    return html`<div class="line">
      <span class="time">${time}</span>
      <span class="action">${line.action}</span>
      <span class="outcome ${line.outcome}">${line.outcome.toUpperCase()}</span>
      <span class="detail" title=${line.detail}>${line.detail}</span>
    </div>`;
  }

  override render(): TemplateResult {
    const lines = this.uiState.logLines;
    return html`
      <header>
        <span class="header-mark" aria-hidden="true"></span>
        <span>Session log</span>
        <span class="count">${lines.length} event${lines.length === 1 ? "" : "s"}</span>
        <span class="spacer"></span>
        <button
          type="button"
          ?disabled=${lines.length === 0}
          @click=${() => uiStore.clearLog()}
        >
          Clear
        </button>
      </header>
      <div class="log" role="log" aria-live="polite" aria-label="Session log">
        ${lines.length === 0
          ? html`<div class="empty">
              No actions yet this session. Backend connection, project
              create/open/close, and theme changes will appear here.
            </div>`
          : lines.map((l) => this.lineView(l))}
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-console-panel": RavelConsolePanel;
  }
}
