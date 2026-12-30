/**
 * MCP monitor surface (PHASE-08).
 *
 * The Rust headless server is real, but this desktop shell does not claim an
 * embedded session until the Tauri command/event bridge is connected. The
 * monitor therefore reports capability boundaries rather than fake clients,
 * latency, or approval history.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { IpcError, ipc } from "../services/ipc-client.js";
import { uiStore } from "../stores/ui-store.js";

interface CapabilityRow {
  label: string;
  detail: string;
  state: "available" | "off" | "guarded";
}

@customElement("ravel-mcp-monitor")
export class RavelMcpMonitor extends LitElement {
  @state() private connection: "checking" | "connected" | "unavailable" = "checking";
  @state() private toolCount: number | null = null;
  @state() private connectionDetail = "Negotiating with the embedded MCP server…";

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
      margin-bottom: var(--sp-6);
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
      line-height: 1.55;
      font-size: var(--fs-sm);
    }
    .rows { margin-top: var(--sp-3); }
    .row {
      display: grid;
      grid-template-columns: 14px 140px 1fr;
      align-items: start;
      gap: 10px;
      padding: 11px 0;
      border-top: 1px solid var(--border);
    }
    .dot {
      width: 8px;
      height: 8px;
      margin-top: 4px;
      border-radius: 50%;
      background: var(--text-3);
    }
    .dot.available { background: var(--ok, #55c78b); }
    .dot.guarded { background: var(--warn, #e2b45c); }
    .label { font-weight: 600; }
    .detail { color: var(--text-2); font-size: var(--fs-sm); }
    dl { margin: var(--sp-3) 0 0; }
    dt {
      margin-top: var(--sp-3);
      color: var(--text-3);
      font: var(--fs-xs) var(--font-mono);
      text-transform: uppercase;
      letter-spacing: .06em;
    }
    dd { margin: 4px 0 0; color: var(--text-1); font: var(--fs-sm) var(--font-mono); }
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
    @media (max-width: 760px) {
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

  private readonly capabilities: CapabilityRow[] = [
    {
      label: "STDIO",
      detail: "Headless ravel-mcp binary is available with a T1 analysis ceiling by default.",
      state: "available",
    },
    {
      label: "Loopback HTTP",
      detail: "Off by default; no listener is created by this desktop shell.",
      state: "off",
    },
    {
      label: "Tool gate",
      detail: "T2+ requests require exact analyst approval; client-forged tiers are ignored.",
      state: "guarded",
    },
    {
      label: "Audit",
      detail: "Every initialize, call, denial, and approval is emitted to the server audit sink.",
      state: "available",
    },
  ];

  private logBoundary(): void {
    uiStore.log(
      "mcp.monitor",
      "info",
      "Embedded MCP event bridge is not connected; no client session is assumed",
    );
  }

  override connectedCallback(): void {
    super.connectedCallback();
    void this.probeEmbeddedServer();
  }

  private async probeEmbeddedServer(): Promise<void> {
    try {
      const initialized = await ipc.mcpDispatch({
        jsonrpc: "2.0",
        id: 1,
        method: "initialize",
        params: {
          protocolVersion: "2025-06-18",
          capabilities: {},
          clientInfo: { name: "ravel-desktop-monitor", version: "0.1.0" },
        },
      });
      if (initialized === null || initialized.error !== undefined) {
        throw new Error(initialized?.error?.message ?? "MCP initialize returned no response");
      }
      const tools = await ipc.mcpDispatch({
        jsonrpc: "2.0",
        id: 2,
        method: "tools/list",
        params: {},
      });
      const result = tools?.result;
      const records = typeof result === "object" && result !== null
        ? result as Record<string, unknown>
        : null;
      const list = Array.isArray(records?.["tools"]) ? records["tools"] : null;
      if (tools === null || tools.error !== undefined || list === null) {
        throw new Error(tools?.error?.message ?? "MCP tools/list returned an invalid result");
      }
      this.connection = "connected";
      this.toolCount = list.length;
      this.connectionDetail = "Embedded JSON-RPC session negotiated successfully.";
    } catch (error) {
      this.connection = "unavailable";
      this.toolCount = null;
      this.connectionDetail = error instanceof IpcError
        ? error.api.message
        : error instanceof Error
          ? error.message
          : "Embedded MCP session could not be verified.";
    }
  }

  override render(): TemplateResult {
    return html`
      <div class="wrap">
        <header>
          <div>
            <h2>MCP monitor</h2>
          </div>
          <span class="badge">Embedded session: ${this.connection}</span>
        </header>
        <div class="layout">
          <section class="card" aria-labelledby="capability-title">
            <h3 id="capability-title">Transport and safety surface</h3>
              <p>${this.connectionDetail}</p>
            <div class="rows">
              ${this.capabilities.map((row) => html`
                <div class="row">
                  <span class="dot ${row.state}" aria-hidden="true"></span>
                  <span class="label">${row.label}</span>
                  <span class="detail">${row.detail}</span>
                </div>
              `)}
            </div>
          </section>
          <aside>
            <section class="card notice" aria-live="polite">
              <h3>Trust boundary</h3>
              <p>Tool output is untrusted data for AI. Findings must cite RAVEL evidence ids before they can be persisted or shown as supported claims.</p>
            </section>
            <section class="card">
              <h3>Session facts</h3>
              <dl>
                <dt>Pending approvals</dt>
                <dd>Not observable in this shell</dd>
                <dt>Connected clients</dt>
                <dd>${this.connection === "connected" ? "1 embedded monitor session" : "Not observable"}</dd>
                <dt>Protocol revision</dt>
                <dd>2025-06-18</dd>
                <dt>Registered tools</dt>
                <dd>${this.toolCount === null ? "Not verified" : this.toolCount}</dd>
              </dl>
              <button type="button" @click=${this.logBoundary}>Record boundary note</button>
            </section>
          </aside>
        </div>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-mcp-monitor": RavelMcpMonitor;
  }
}
