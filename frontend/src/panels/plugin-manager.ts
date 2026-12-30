/**
 * Plugin Manager surface (PLAN-1 PHASE-17).
 *
 * Package discovery and execution are intentionally not inferred in the
 * browser. Until the runtime IPC bridge is available, the manager exposes the
 * permission model and an explicit unavailable state.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { uiStore } from "../stores/ui-store.js";

type CapabilityState = "requested" | "approved" | "denied";

interface CapabilityRow {
  label: string;
  state: CapabilityState;
  rationale: string;
}

@customElement("ravel-plugin-manager")
export class RavelPluginManager extends LitElement {
  @state() private permissionDialog = false;
  private dialogTrigger: HTMLElement | null = null;
  private dialogWasOpen = false;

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
      grid-template-columns: minmax(0, 1fr) 320px;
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
    .notice {
      border-left: 3px solid var(--accent);
      background: var(--accent-wash);
      padding: var(--sp-3);
    }
    .notice p { margin: 4px 0 0; }
    .empty {
      display: grid;
      place-items: center;
      min-height: 230px;
      margin-top: var(--sp-4);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      color: var(--text-2);
      text-align: center;
      padding: var(--sp-5);
    }
    .empty strong { display: block; color: var(--text-1); }
    .empty p { max-width: 460px; }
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
    button:focus-visible { outline: var(--focus-ring); outline-offset: 2px; }
    .capabilities { margin-top: var(--sp-3); }
    .capability {
      display: grid;
      grid-template-columns: 1fr auto;
      gap: var(--sp-3);
      padding: 10px 0;
      border-top: 1px solid var(--border);
      font-size: var(--fs-sm);
    }
    .capability small { display: block; margin-top: 3px; color: var(--text-3); }
    .state {
      align-self: start;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      padding: 3px 7px;
      color: var(--text-2);
      font: var(--fs-xs) var(--font-mono);
    }
    .state.denied { color: var(--text-3); }
    .audit {
      margin: var(--sp-3) 0 0;
      padding-left: 18px;
      color: var(--text-2);
      font-size: var(--fs-sm);
    }
    .audit li + li { margin-top: 8px; }
    .dialog-backdrop {
      position: fixed;
      inset: 0;
      display: grid;
      place-items: center;
      z-index: 10;
      background: rgb(0 0 0 / 58%);
      padding: var(--sp-4);
    }
    .dialog {
      width: min(540px, 100%);
      border: 1px solid var(--border-strong);
      border-radius: var(--r-dialog);
      background: var(--bg-1);
      padding: var(--sp-5);
      box-shadow: var(--shadow-dialog);
    }
    .dialog-actions { display: flex; gap: var(--sp-2); }
    @media (max-width: 820px) {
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
    { label: "Read graph", state: "requested", rationale: "Requires explicit read-only approval." },
    { label: "Write annotations", state: "denied", rationale: "Mutation remains denied by default." },
    { label: "Filesystem: project-read", state: "denied", rationale: "No host permission has been granted." },
    { label: "Network", state: "denied", rationale: "Outbound access is denied by default." },
    { label: "Native-trusted runtime", state: "denied", rationale: "Requires a separate analyst approval." },
  ];

  private installPackage(): void {
    uiStore.log("plugin.manager", "info", "Plugin discovery is unavailable: runtime IPC bridge is not connected");
  }

  override updated(): void {
    if (this.permissionDialog && !this.dialogWasOpen) {
      this.shadowRoot
        ?.querySelector<HTMLButtonElement>("[data-permission-close]")
        ?.focus();
    }
    this.dialogWasOpen = this.permissionDialog;
  }

  private openPermissionDialog(event: Event): void {
    this.dialogTrigger = event.currentTarget instanceof HTMLElement
      ? event.currentTarget
      : null;
    this.permissionDialog = true;
  }

  private closePermissionDialog(): void {
    this.permissionDialog = false;
    const trigger = this.dialogTrigger;
    if (trigger !== null && trigger.isConnected) {
      trigger.focus();
    }
    this.dialogTrigger = null;
  }

  override render(): TemplateResult {
    return html`
      <div class="wrap">
        <header>
          <div>
            <h2>Plugin manager</h2>
          </div>
          <span class="badge">No packages discovered</span>
        </header>
        <div class="layout">
          <main class="card">
            <h3>Installed packages</h3>
            <p>Packages are validated before staging. Runtime, capabilities, limits, publisher, and licence remain visible before trust.</p>
            <button type="button" @click=${this.installPackage}>Discover packages</button>
            <div class="empty" aria-live="polite">
              <div>
                <strong>Plugin discovery unavailable</strong>
                <p>No package, version, publisher, or execution status is being invented. Connect the runtime service to inspect a real package directory.</p>
              </div>
            </div>
          </main>
          <aside>
            <section class="card notice">
              <h3>Pre-trust permission review</h3>
              <p>Requested capabilities are never effective capabilities. Approval intersects the request with the analyst grant.</p>
              <button type="button" @click=${this.openPermissionDialog}>Review permission model</button>
            </section>
            <section class="card">
              <h3>Effective capability preview</h3>
              <div class="capabilities">
                ${this.capabilities.map((capability) => html`
                  <div class="capability">
                    <div>${capability.label}<small>${capability.rationale}</small></div>
                    <span class="state ${capability.state}">${capability.state}</span>
                  </div>
                `)}
              </div>
            </section>
            <section class="card">
              <h3>Audit boundary</h3>
              <ul class="audit">
                <li>Install and update decisions are auditable.</li>
                <li>Disable, stop, and failure recover only through fresh approval.</li>
                <li>Resource exhaustion produces a failed state.</li>
              </ul>
            </section>
          </aside>
        </div>
        ${this.permissionDialog ? html`
          <div class="dialog-backdrop" @click=${this.closePermissionDialog}>
            <section class="dialog" role="dialog" aria-modal="true" aria-labelledby="permission-title" @click=${(event: Event) => event.stopPropagation()} @keydown=${(event: KeyboardEvent) => { if (event.key === "Escape") { event.preventDefault(); this.closePermissionDialog(); } }}>
              <h3 id="permission-title">Permission review</h3>
              <p>The runtime service is not connected, so this view cannot approve a package or claim that a capability is active.</p>
              <ul class="audit">
                <li>Wasm is the default untrusted runtime.</li>
                <li>Filesystem and network default to deny.</li>
                <li>Native-trusted requires explicit separate approval.</li>
                <li>Fuel, memory, and wall-clock limits are mandatory.</li>
              </ul>
              <div class="dialog-actions">
                <button type="button" data-permission-close @click=${this.closePermissionDialog}>Close review</button>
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
    "ravel-plugin-manager": RavelPluginManager;
  }
}
