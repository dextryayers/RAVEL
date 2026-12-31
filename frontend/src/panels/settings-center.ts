/**
 * `ravel-settings-center` - central settings for the whole workstation.
 *
 * One place for appearance, panel layout, AI state, and integrations.
 * Every control writes through the same stores the shell uses; facts
 * about the backend, provider, and MCP tools come from live IPC probes
 * and are shown as unavailable when a probe cannot answer.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { IpcError, ipc } from "../services/ipc-client.js";
import {
  projectStore,
  type ProjectState,
} from "../stores/project-store.js";
import {
  uiStore,
  type Density,
  type FontScale,
  type Theme,
  type UiState,
} from "../stores/ui-store.js";
import {
  workspaceStore,
  type WorkspaceState,
} from "../stores/workspace-store.js";

type OnboardingStatus = Awaited<ReturnType<typeof ipc.onboardingStatus>>;

interface McpToolSummary {
  name: string;
  description: string;
}

@customElement("ravel-settings-center")
export class RavelSettingsCenter extends LitElement {
  @state() private uiState: UiState = uiStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private status: OnboardingStatus | null = null;
  @state() private mcpTools: McpToolSummary[] | null = null;
  @state() private mcpLoading = false;
  @state() private mcpError: string | null = null;

  private unsubscribes: Array<() => void> = [];

  static override styles = css`
    @keyframes rise {
      from {
        opacity: 0;
        transform: translateY(8px);
      }
      to {
        opacity: 1;
        transform: translateY(0);
      }
    }
    :host {
      display: block;
      height: 100%;
      min-width: 0;
      min-height: 0;
      overflow: auto;
      background: var(--bg-0);
      color: var(--text-1);
    }
    .wrap {
      max-width: 1020px;
      margin: 0 auto;
      padding: var(--sp-8) var(--sp-6);
    }
    header {
      margin-bottom: var(--sp-6);
      animation: rise var(--dur-slow) var(--ease-out) both;
    }
    h2 {
      margin: 0;
      font-size: 26px;
      font-weight: 800;
      letter-spacing: -0.01em;
    }
    .sub {
      margin: 6px 0 0;
      color: var(--text-2);
      font-size: var(--fs-sm);
    }
    h3 {
      margin: 0 0 var(--sp-2);
      font-size: var(--fs-title);
      font-weight: 650;
    }
    .layout {
      display: grid;
      grid-template-columns: minmax(0, 1.35fr) minmax(290px, .65fr);
      gap: var(--sp-4);
      align-items: start;
    }
    .card {
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-1);
      padding: var(--sp-5);
      animation: rise var(--dur-slow) var(--ease-out) both;
      transition:
        transform var(--dur-normal) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        box-shadow var(--dur-fast) var(--ease-out);
    }
    .card:hover {
      transform: translateY(-2px);
      border-color: var(--border-strong);
      box-shadow: var(--shadow-card);
    }
    .card + .card {
      margin-top: var(--sp-4);
    }
    .card p {
      margin: var(--sp-2) 0 0;
      color: var(--text-2);
      font-size: var(--fs-sm);
      line-height: 1.55;
    }
    .seg-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: var(--sp-4);
      padding: var(--sp-3) 0;
      border-top: 1px solid var(--border);
    }
    .seg-row:first-of-type {
      border-top: 0;
    }
    .seg-label {
      font-weight: 650;
      font-size: var(--fs-sm);
    }
    .seg-help {
      color: var(--text-3);
      font-size: var(--fs-xs);
      margin-top: 2px;
    }
    .seg {
      display: inline-flex;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      overflow: hidden;
      flex: none;
    }
    .seg button {
      border: 0;
      border-right: 1px solid var(--border);
      border-radius: 0;
      min-height: 30px;
      padding: 0 var(--sp-3);
      background: var(--bg-2);
      color: var(--text-2);
      cursor: pointer;
      font-weight: 600;
      transition:
        background var(--dur-fast) var(--ease-out),
        color var(--dur-fast) var(--ease-out);
    }
    .seg button:last-child {
      border-right: 0;
    }
    .seg button[aria-pressed="true"] {
      background: var(--active-bg);
      color: var(--accent-strong);
    }
    .toggle-list {
      display: grid;
      gap: var(--sp-2);
      margin-top: var(--sp-3);
    }
    .toggle-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      padding: var(--sp-2) var(--sp-3);
    }
    .toggle-name {
      font-weight: 600;
      font-size: var(--fs-sm);
    }
    .toggle-state {
      color: var(--text-3);
      font-size: var(--fs-xs);
      font-family: var(--font-mono);
      margin-left: var(--sp-2);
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
      transition:
        transform var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        color var(--dur-fast) var(--ease-out);
    }
    button:hover:not(:disabled) {
      transform: translateY(-1px);
      background: var(--bg-3);
      border-color: var(--border-strong);
    }
    button:active:not(:disabled) { transform: translateY(0); }
    button:focus-visible {
      outline: var(--focus-ring);
      outline-offset: var(--focus-offset);
    }
    button:disabled {
      cursor: not-allowed;
      opacity: 0.55;
    }
    button.primary {
      background: var(--accent);
      border-color: var(--accent);
      color: var(--on-accent);
    }
    button.primary:hover:not(:disabled) {
      background: var(--accent-strong);
      border-color: var(--accent-strong);
    }
    .actions {
      display: flex;
      flex-wrap: wrap;
      gap: var(--sp-2);
      margin-top: var(--sp-4);
    }
    .fact {
      display: grid;
      grid-template-columns: 150px 1fr;
      gap: var(--sp-3);
      padding: 10px 0;
      border-top: 1px solid var(--border);
      font-size: var(--fs-sm);
    }
    .fact dt {
      color: var(--text-3);
      font: 700 var(--fs-xs) var(--font-mono);
      text-transform: uppercase;
      letter-spacing: 0.06em;
    }
    .fact dd {
      margin: 0;
      overflow-wrap: anywhere;
    }
    .tool-list {
      margin-top: var(--sp-3);
    }
    .tool {
      padding: 8px 0;
      border-top: 1px solid var(--border);
    }
    .tool-name {
      font-family: var(--font-mono);
      font-size: var(--fs-sm);
      font-weight: 700;
      color: var(--accent-strong);
    }
    .tool-desc {
      color: var(--text-2);
      font-size: var(--fs-xs);
      margin-top: 2px;
      line-height: 1.45;
    }
    .error-text {
      color: var(--err);
      font-size: var(--fs-sm);
    }
    .mono {
      font-family: var(--font-mono);
    }
    @media (max-width: 860px) {
      .layout {
        grid-template-columns: 1fr;
      }
      .fact {
        grid-template-columns: 1fr;
        gap: 4px;
      }
      .seg-row {
        align-items: flex-start;
        flex-direction: column;
      }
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
      uiStore.subscribe((s) => {
        this.uiState = s;
      }),
      workspaceStore.subscribe((s) => {
        this.workspaceState = s;
      }),
      projectStore.subscribe((s) => {
        this.projectState = s;
      }),
    );
    void this.loadStatus();
    void this.probeMcp();
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    for (const unsubscribe of this.unsubscribes) unsubscribe();
    this.unsubscribes = [];
  }

  private async loadStatus(): Promise<void> {
    try {
      this.status = await ipc.onboardingStatus();
    } catch {
      this.status = null;
    }
  }

  private async probeMcp(): Promise<void> {
    this.mcpLoading = true;
    this.mcpError = null;
    try {
      const initialized = await ipc.mcpDispatch({
        jsonrpc: "2.0",
        id: 11,
        method: "initialize",
        params: {
          protocolVersion: "2025-06-18",
          capabilities: {},
          clientInfo: { name: "ravel-desktop-settings", version: "0.1.0" },
        },
      });
      if (initialized === null || initialized.error !== undefined) {
        throw new Error(initialized?.error?.message ?? "MCP initialize returned no response");
      }
      const tools = await ipc.mcpDispatch({
        jsonrpc: "2.0",
        id: 12,
        method: "tools/list",
        params: {},
      });
      const result = tools?.result;
      const records =
        typeof result === "object" && result !== null
          ? (result as Record<string, unknown>)
          : null;
      const list = Array.isArray(records?.["tools"]) ? records["tools"] : null;
      if (tools === null || tools.error !== undefined || list === null) {
        throw new Error(tools?.error?.message ?? "MCP tools/list returned an invalid result");
      }
      this.mcpTools = list.flatMap((item): McpToolSummary[] => {
        if (typeof item !== "object" || item === null) return [];
        const record = item as Record<string, unknown>;
        const name = record["name"];
        const description = record["description"];
        if (typeof name !== "string" || name === "") return [];
        return [
          {
            name,
            description: typeof description === "string" ? description : "",
          },
        ];
      });
    } catch (error) {
      this.mcpTools = null;
      this.mcpError =
        error instanceof IpcError
          ? error.api.message
          : error instanceof Error
            ? error.message
            : "Embedded MCP session could not be verified.";
    } finally {
      this.mcpLoading = false;
    }
  }

  private seg<T extends string>(
    label: string,
    help: string,
    value: T,
    options: ReadonlyArray<{ value: T; label: string }>,
    apply: (next: T) => void,
  ): TemplateResult {
    return html`<div class="seg-row">
      <div>
        <div class="seg-label">${label}</div>
        <div class="seg-help">${help}</div>
      </div>
      <div class="seg" role="group" aria-label=${label}>
        ${options.map(
          (option) => html`<button
            type="button"
            aria-pressed=${option.value === value ? "true" : "false"}
            @click=${() => apply(option.value)}
          >
            ${option.label}
          </button>`,
        )}
      </div>
    </div>`;
  }

  private panelToggle(
    label: string,
    open: boolean,
    apply: (next: boolean) => void,
  ): TemplateResult {
    return html`<div class="toggle-row">
      <span><span class="toggle-name">${label}</span><span class="toggle-state">${open ? "visible" : "hidden"}</span></span>
      <button
        type="button"
        aria-pressed=${open ? "true" : "false"}
        aria-label=${`Toggle ${label} panel`}
        @click=${() => apply(!open)}
      >
        ${open ? "Hide" : "Show"}
      </button>
    </div>`;
  }

  private applyPreset(kind: "code" | "focus" | "compact"): void {
    if (kind === "code") {
      workspaceStore.setExplorerOpen(true);
      workspaceStore.setInspectorOpen(true);
      workspaceStore.setConsoleOpen(true);
      workspaceStore.setPanelWidths(272, 308);
      workspaceStore.setBottomHeight(190);
    } else if (kind === "focus") {
      workspaceStore.setExplorerOpen(false);
      workspaceStore.setInspectorOpen(false);
      workspaceStore.setConsoleOpen(true);
      workspaceStore.setPanelWidths(272, 308);
      workspaceStore.setBottomHeight(150);
    } else {
      workspaceStore.setExplorerOpen(true);
      workspaceStore.setInspectorOpen(true);
      workspaceStore.setConsoleOpen(false);
      workspaceStore.setPanelWidths(220, 260);
      workspaceStore.setBottomHeight(120);
    }
    uiStore.log("workspace.layout.preset", "ok", `preset=${kind}`);
  }

  private resetPanelSizes(): void {
    workspaceStore.setPanelWidths(272, 308);
    workspaceStore.setBottomHeight(190);
    uiStore.log("workspace.layout.reset", "ok", "Panel sizes reset to defaults");
  }

  private renderDiagnostics(): TemplateResult {
    const status = this.status;
    const ping = this.projectState.ping;
    const project = this.projectState.project;
    const facts: Array<[string, string]> = [
      ["Backend", status?.backend_state ?? this.projectState.status],
      ["App", status?.app_version ?? ping?.app_version ?? "unknown"],
      ["API", String(status?.api_version ?? ping?.api_version ?? "unknown")],
      ["Project", project !== null ? `${project.name} · schema ${project.schema_version}` : "none open"],
      ["Sample project", status?.sample_project_state ?? "unavailable"],
    ];
    return html`<dl style="margin:0">
      ${facts.map(
        ([label, value]) => html`<div class="fact"><dt>${label}</dt><dd>${value}</dd></div>`,
      )}
    </dl>`;
  }

  override render(): TemplateResult {
    const ui = this.uiState;
    const ws = this.workspaceState;
    return html`
      <div class="wrap">
        <header>
          <h2>Settings</h2>
          <p class="sub">Appearance, layout, AI, and integrations for the whole workstation in one place.</p>
        </header>
        <div class="layout">
          <main>
            <section class="card" aria-labelledby="sc-appearance">
              <h3 id="sc-appearance">Appearance</h3>
              ${this.seg<Theme>("Theme", "Applies instantly and persists with the project layout.", ui.theme, [
                { value: "dark", label: "Dark" },
                { value: "light", label: "Light" },
              ], (next) => uiStore.setTheme(next))}
              ${this.seg<Density>("Density", "Row and control height across every panel.", ui.density, [
                { value: "comfortable", label: "Comfortable" },
                { value: "compact", label: "Compact" },
              ], (next) => uiStore.setDensity(next))}
              ${this.seg<FontScale>("Text size", "Scales interface text, editor text keeps its own size.", ui.fontScale, [
                { value: "small", label: "Small" },
                { value: "medium", label: "Medium" },
                { value: "large", label: "Large" },
              ], (next) => uiStore.setFontScale(next))}
            </section>

            <section class="card" aria-labelledby="sc-panels">
              <h3 id="sc-panels">Panels and layout</h3>
              <p>Drag any panel divider to resize the explorer, right panel, or console, or focus a divider and use the arrow keys. Double-click a divider to reset only that panel. The right panel tab (Inspector, Live Code, or AI and MCP) and all sizes persist with the project.</p>
              <div class="toggle-list">
                ${this.panelToggle(`Explorer · ${ws.leftWidth}px`, ws.explorerOpen, (next) => workspaceStore.setExplorerOpen(next))}
                ${this.panelToggle(`Inspector · ${ws.rightWidth}px`, ws.inspectorOpen, (next) => workspaceStore.setInspectorOpen(next))}
                ${this.panelToggle(`Console · ${ws.bottomHeight}px`, ws.consoleOpen, (next) => workspaceStore.setConsoleOpen(next))}
              </div>
              <div class="actions">
                <button type="button" @click=${() => this.applyPreset("code")}>Code layout</button>
                <button type="button" @click=${() => this.applyPreset("focus")}>Focus center</button>
                <button type="button" @click=${() => this.applyPreset("compact")}>Compact panels</button>
                <button type="button" @click=${this.resetPanelSizes}>Reset sizes</button>
              </div>
              <p>Double-click a divider to reset only that panel size.</p>
            </section>

            <section class="card" aria-labelledby="sc-ai">
              <h3 id="sc-ai">AI investigator</h3>
              <dl style="margin:0">
                <div class="fact">
                  <dt>Provider</dt>
                  <dd>${this.status?.ai_provider_state ?? "not assessed"}</dd>
                </div>
              </dl>
              <p>
                The investigator prepares bounded evidence from the selected binary. No
                provider is called from the desktop panel, and a response is only
                trusted after it cites evidence.
              </p>
              <div class="actions">
                <button type="button" class="primary" @click=${() => workspaceStore.setRightTab("ai")}>
                  Open AI and MCP panel tab
                </button>
                <button type="button" @click=${() => workspaceStore.openView("ai")}>
                  Open AI Investigator view
                </button>
                <button type="button" @click=${() => workspaceStore.openView("mcp")}>
                  Open MCP monitor
                </button>
              </div>
            </section>
          </main>

          <aside>
            <section class="card" aria-labelledby="sc-integrations">
              <h3 id="sc-integrations">Integrations</h3>
              <p>
                Embedded MCP server:
                ${this.mcpLoading
                  ? "checking"
                  : this.mcpTools !== null
                    ? `${this.mcpTools.length} tools available`
                    : "unavailable"}
              </p>
              ${this.mcpError !== null ? html`<p class="error-text" role="alert">${this.mcpError}</p>` : ""}
              <div class="tool-list">
                ${this.mcpTools !== null
                  ? this.mcpTools.map(
                      (tool) => html`<div class="tool">
                        <div class="tool-name">${tool.name}</div>
                        ${tool.description !== ""
                          ? html`<div class="tool-desc">${tool.description}</div>`
                          : ""}
                      </div>`,
                    )
                  : ""}
              </div>
              <div class="actions">
                <button type="button" ?disabled=${this.mcpLoading} @click=${() => void this.probeMcp()}>
                  ${this.mcpLoading ? "Checking" : "Refresh tools"}
                </button>
                <button type="button" @click=${() => workspaceStore.openView("plugins")}>Plugins</button>
                <button type="button" @click=${() => workspaceStore.openView("release")}>Release center</button>
              </div>
            </section>

            <section class="card" aria-labelledby="sc-diagnostics">
              <h3 id="sc-diagnostics">Diagnostics</h3>
              ${this.renderDiagnostics()}
            </section>
          </aside>
        </div>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-settings-center": RavelSettingsCenter;
  }
}
