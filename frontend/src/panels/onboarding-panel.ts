/**
 * First-run launch surface (PHASE-14, UI part 3).
 *
 * This page owns exactly one job: create a new project or open an existing
 * one, then hand over to the live workspace. Binary import, analysis, AI,
 * and settings live inside the workspace after a project is open. Provider
 * setup and sample projects remain explicitly unassessed/unavailable until
 * their backend probes exist.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import type { ApiError, OnboardingStatusDto } from "../contracts/dto.js";
import { IpcError, ipc } from "../services/ipc-client.js";
import { projectStore, type ProjectState } from "../stores/project-store.js";
import { uiStore } from "../stores/ui-store.js";
import { workspaceStore } from "../stores/workspace-store.js";

function toError(error: unknown): ApiError {
  if (error instanceof IpcError) return error.api;
  return {
    code: "INTERNAL",
    message: error instanceof Error ? error.message : "Onboarding status could not be loaded.",
    retryable: false,
    hint: "Open the RAVEL desktop app, then retry.",
  };
}

@customElement("ravel-onboarding-panel")
export class RavelOnboardingPanel extends LitElement {
  @state() private status: OnboardingStatusDto | null = null;
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private loading = false;
  @state() private busy = false;
  @state() private error: ApiError | null = null;
  @state() private createDir = "";
  @state() private createName = "";
  @state() private openDir = "";

  private unsubscribe: (() => void) | null = null;

  static override styles = css`
    @keyframes rise {
      from {
        opacity: 0;
        transform: translateY(10px);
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
      max-width: 1060px;
      margin: 0 auto;
      padding: var(--sp-8) var(--sp-6) var(--sp-8);
    }
    .rise { animation: rise var(--dur-slow) var(--ease-out) both; }
    .d1 { animation-delay: 60ms; }
    .d2 { animation-delay: 140ms; }
    .d3 { animation-delay: 220ms; }
    .d4 { animation-delay: 300ms; }
    header {
      display: flex;
      justify-content: space-between;
      align-items: flex-end;
      gap: var(--sp-4);
      margin-bottom: var(--sp-6);
    }
    .brand-lockup {
      display: flex;
      align-items: center;
      gap: var(--sp-4);
    }
    .brand-logo {
      width: 58px;
      height: 58px;
      border-radius: 16px;
      border: 1px solid var(--border-strong);
      box-shadow: var(--shadow-card);
      transition: transform var(--dur-normal) var(--ease-spring);
    }
    .brand-lockup:hover .brand-logo {
      transform: rotate(-3deg) scale(1.04);
    }
    .brand-sub {
      color: var(--text-3);
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      letter-spacing: 0.16em;
      text-transform: uppercase;
      margin-top: 4px;
    }
    h2, h3 { margin: 0; }
    h2 { font-size: 26px; font-weight: 800; letter-spacing: -0.01em; }
    h3 { font-size: var(--fs-ui); font-weight: 700; }
    .badge {
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-1);
      color: var(--text-2);
      font: var(--fs-xs) var(--font-mono);
      padding: 7px 10px;
      white-space: nowrap;
    }
    .paths {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: var(--sp-4);
      align-items: stretch;
    }
    .card {
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-1);
      padding: var(--sp-5);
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
    .paths { perspective: 900px; }
    .path-card:hover {
      transform: translateY(-3px) rotateX(1deg);
    }
    .path-card:focus-within {
      border-color: var(--accent);
      box-shadow: 0 0 0 3px var(--accent-wash);
    }
    .card + .card { margin-top: var(--sp-4); }
    .paths .card + .card { margin-top: 0; }
    .path-card.create { border-top: 3px solid var(--accent); }
    .path-card.open { border-top: 3px solid var(--accent-2); }
    .step-num {
      font: 800 22px var(--font-mono);
      color: var(--accent);
      line-height: 1;
    }
    .path-card.open .step-num { color: var(--accent-2); }
    .path-desc { margin: var(--sp-2) 0 0; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.55; }
    .error { border-left: 3px solid var(--err); background: var(--bg-2); margin-bottom: var(--sp-4); }
    .error p { margin: 4px 0 0; color: var(--text-2); font-size: var(--fs-sm); }
    .facts { display: grid; grid-template-columns: repeat(3, 1fr); gap: 0 var(--sp-5); margin-top: var(--sp-2); }
    .fact {
      display: grid;
      gap: 3px;
      padding: 10px 0;
      border-top: 1px solid var(--border);
      font-size: var(--fs-sm);
    }
    .fact dt { color: var(--text-3); font: 700 var(--fs-xs) var(--font-mono); text-transform: uppercase; letter-spacing: 0.08em; }
    .fact dd { margin: 0; overflow-wrap: anywhere; }
    .nextsteps {
      display: grid;
      grid-template-columns: repeat(3, 1fr);
      gap: var(--sp-3);
      margin-top: var(--sp-4);
    }
    .nextstep {
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-2);
      padding: var(--sp-4);
      transition:
        transform var(--dur-normal) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out);
    }
    .nextstep:hover { transform: translateY(-2px); border-color: var(--accent-dim); }
    .nextstep strong { display: block; margin-bottom: 4px; font-size: var(--fs-sm); }
    .nextstep span { color: var(--text-2); font-size: var(--fs-sm); line-height: 1.5; }
    .capabilities {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: var(--sp-4);
      margin-top: var(--sp-4);
    }
    .capabilities .card + .card { margin-top: 0; }
    .capabilities p { margin: var(--sp-2) 0 0; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.55; }
    .actions { display: flex; flex-wrap: wrap; gap: var(--sp-2); margin-top: var(--sp-4); }
    button {
      min-height: var(--control-h);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      padding: 0 var(--sp-3);
      cursor: pointer;
      font-weight: 650;
      transition:
        transform var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out);
    }
    button:hover:not(:disabled) {
      transform: translateY(-1px);
      border-color: var(--accent-dim);
      background: var(--bg-3);
    }
    button:active:not(:disabled) { transform: translateY(0); }
    button:focus-visible, input:focus-visible { outline: var(--focus-ring); outline-offset: 2px; }
    button:disabled { cursor: not-allowed; opacity: .55; }
    button.primary {
      background: var(--accent);
      border-color: var(--accent);
      color: var(--on-accent);
    }
    button.primary:hover:not(:disabled) { background: var(--accent-strong); border-color: var(--accent-strong); }
    button.grow { flex: 1; }
    form { display: grid; gap: var(--sp-3); margin-top: var(--sp-4); }
    label { display: grid; gap: 6px; color: var(--text-2); font-size: var(--fs-sm); font-weight: 650; }
    input {
      min-height: var(--control-h);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-0);
      color: var(--text-1);
      padding: 0 var(--sp-3);
      font: var(--fs-sm) var(--font-mono);
      transition:
        border-color var(--dur-fast) var(--ease-out),
        box-shadow var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out);
    }
    input:focus {
      border-color: var(--accent);
      box-shadow: 0 0 0 3px var(--accent-wash);
      background: var(--bg-2);
      outline: none;
    }
    .field-row { display: flex; gap: var(--sp-2); }
    .field-row input { flex: 1; min-width: 0; }
    .mono { font-family: var(--font-mono); }
    .muted { color: var(--text-2); }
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
    ::selection { background: var(--accent-wash); color: var(--text-1); }
    :focus-visible { outline: var(--focus-ring); outline-offset: var(--focus-offset); }
    @media (max-width: 900px) {
      .wrap { padding: var(--sp-4); }
      header { display: block; }
      .badge { display: inline-block; margin-top: var(--sp-3); }
      .paths, .capabilities, .nextsteps { grid-template-columns: 1fr; }
      .paths .card + .card, .capabilities .card + .card { margin-top: 0; }
      .facts { grid-template-columns: 1fr 1fr; }
    }
  `;

  override connectedCallback(): void {
    super.connectedCallback();
    this.unsubscribe = projectStore.subscribe((state) => {
      this.projectState = state;
    });
    void this.load();
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.unsubscribe?.();
    this.unsubscribe = null;
  }

  /** Move keyboard focus to the Create-project directory input. */
  focusCreateDir(): void {
    const el = this.renderRoot.querySelector<HTMLInputElement>("#create-dir");
    el?.focus();
    el?.select();
  }

  /** Move keyboard focus to the Open-project directory input. */
  focusOpenDir(): void {
    const el = this.renderRoot.querySelector<HTMLInputElement>("#open-dir");
    el?.focus();
    el?.select();
  }

  private get backendAvailable(): boolean {
    return (
      this.error === null &&
      this.projectState.status !== "error" &&
      (this.status !== null || this.projectState.ping !== null)
    );
  }

  private async load(): Promise<void> {
    this.loading = true;
    this.error = null;
    try {
      this.status = await ipc.onboardingStatus();
    } catch (error) {
      this.status = null;
      this.error = toError(error);
      uiStore.log("onboarding", "error", this.error.message);
    } finally {
      this.loading = false;
    }
  }

  private async pickCreateDir(): Promise<void> {
    this.error = null;
    try {
      const picked = await ipc.pickProjectDir();
      if (picked !== null) this.createDir = picked;
    } catch (error) {
      this.error = toError(error);
    }
  }

  private async pickOpenDir(): Promise<void> {
    this.error = null;
    try {
      const picked = await ipc.pickProjectDir();
      if (picked !== null) this.openDir = picked;
    } catch (error) {
      this.error = toError(error);
    }
  }

  private async createProject(event: Event): Promise<void> {
    event.preventDefault();
    this.busy = true;
    this.error = null;
    const result = await projectStore.create(this.createDir.trim(), this.createName.trim());
    this.busy = false;
    if (!result.ok) {
      this.error = result.error;
      uiStore.log("onboarding", "error", result.error.message);
      return;
    }
    uiStore.log("onboarding", "ok", `Project created: ${result.value.name}`);
    await this.load();
  }

  private async openProjectPath(dir: string): Promise<void> {
    const result = await projectStore.open(dir);
    if (!result.ok) {
      this.error = result.error;
      uiStore.log("onboarding", "error", result.error.message);
      return;
    }
    uiStore.log("onboarding", "ok", `Project opened: ${result.value.name}`);
    await this.load();
  }

  private async openProject(event: Event): Promise<void> {
    event.preventDefault();
    this.busy = true;
    this.error = null;
    try {
      let dir = this.openDir.trim();
      if (dir === "") {
        const picked = await ipc.pickProjectDir();
        if (picked === null) return;
        dir = picked;
        this.openDir = picked;
      }
      await this.openProjectPath(dir);
    } catch (error) {
      this.error = toError(error);
    } finally {
      this.busy = false;
    }
  }

  private openOverview(): void {
    workspaceStore.openView("overview");
    uiStore.log("onboarding", "info", "Opened project overview");
  }

  private renderFacts(): TemplateResult {
    const status = this.status;
    const project = this.projectState.project;
    const facts: Array<[string, string]> = [
      ["Backend", status?.backend_state ?? (this.backendAvailable ? "connected" : "unavailable")],
      ["App", status?.app_version ?? this.projectState.ping?.app_version ?? "unknown"],
      ["API", String(status?.api_version ?? this.projectState.ping?.api_version ?? "unknown")],
      [
        "Project",
        project !== null
          ? `${project.name} · schema ${project.schema_version}`
          : status?.project_open
            ? "open"
            : "none open",
      ],
      ["AI provider", status?.ai_provider_state ?? "not_assessed"],
      ["Sample project", status?.sample_project_state ?? "unavailable"],
    ];
    return html`
      <dl class="facts" style="margin:0">
        ${facts.map(
          ([label, value]) => html`
            <div class="fact">
              <dt>${label}</dt>
              <dd>${value}</dd>
            </div>
          `,
        )}
      </dl>
    `;
  }

  override render(): TemplateResult {
    const canUseBackend = this.backendAvailable && !this.busy;
    return html`
      <div class="wrap" aria-busy=${this.loading || this.busy ? "true" : "false"}>
        <header class="rise">
          <div class="brand-lockup">
            <img class="brand-logo" src="/logo.png" alt="" width="58" height="58" />
            <div>
              <h2>Start your reverse engineering session</h2>
              <div class="brand-sub">RAVEL · Launch</div>
            </div>
          </div>
          <span class="badge">${this.loading ? "checking backend" : this.backendAvailable ? "backend connected" : "backend unavailable"}</span>
        </header>

        ${this.error !== null
          ? html`
              <section class="card error" role="alert">
                <h3>Action failed</h3>
                <p>${this.error.message}</p>
                ${this.error.hint !== undefined ? html`<p>${this.error.hint}</p>` : ""}
              </section>
            `
          : ""}

        <div class="paths">
          <section class="card path-card create rise d1" aria-label="Create project">
            <div class="step-num" aria-hidden="true">01</div>
            <h3 style="margin-top:8px">Create a new project</h3>
            <p class="path-desc">
              A project is one directory holding the versioned database plus
              artifacts, backups, and exports. Create it here, then import
              binaries inside the live workspace.
            </p>
            <form @submit=${this.createProject}>
              <label>
                Project directory
                <span class="field-row">
                  <input
                    id="create-dir"
                    required
                    .value=${this.createDir}
                    @input=${(event: Event) => {
                      this.createDir = (event.target as HTMLInputElement).value;
                    }}
                    placeholder="/path/to/project"
                  />
                  <button type="button" ?disabled=${!canUseBackend} @click=${this.pickCreateDir}>Browse</button>
                </span>
              </label>
              <label>
                Project name
                <input
                  id="create-name"
                  required
                  .value=${this.createName}
                  @input=${(event: Event) => {
                    this.createName = (event.target as HTMLInputElement).value;
                  }}
                  placeholder="Analysis project"
                />
              </label>
              <button type="submit" class="primary grow" ?disabled=${!canUseBackend}>
                ${this.busy ? "Creating project..." : "Create project and enter workspace"}
              </button>
            </form>
          </section>

          <section class="card path-card open rise d2" aria-label="Open project">
            <div class="step-num" aria-hidden="true">02</div>
            <h3 style="margin-top:8px">Open an existing project</h3>
            <p class="path-desc">
              Point RAVEL at a project directory created by this build. The
              session opens directly in the live workspace with your saved
              layout, selection, and panels.
            </p>
            <form @submit=${this.openProject}>
              <label>
                Project directory
                <span class="field-row">
                  <input
                    id="open-dir"
                    .value=${this.openDir}
                    @input=${(event: Event) => {
                      this.openDir = (event.target as HTMLInputElement).value;
                    }}
                    placeholder="/path/to/project"
                  />
                  <button type="button" ?disabled=${!canUseBackend} @click=${this.pickOpenDir}>Browse</button>
                </span>
              </label>
              <p class="path-desc" style="margin-top:0">
                Leave the field empty and use the button to pick a directory
                with the native folder picker. Shortcut: Ctrl+Shift+O.
              </p>
              <button type="submit" class="primary grow" ?disabled=${!canUseBackend}>
                ${this.busy ? "Opening project..." : "Open project"}
              </button>
            </form>
          </section>
        </div>

        <section class="card rise d3" aria-label="Session status" style="margin-top:var(--sp-4)">
          <h3>Session status</h3>
          ${this.renderFacts()}
          <div class="actions">
            <button type="button" @click=${this.load} ?disabled=${this.loading}>Refresh status</button>
            ${this.projectState.project !== null
              ? html`<button type="button" @click=${this.openOverview}>Open project overview</button>`
              : ""}
          </div>
          ${!this.backendAvailable
            ? html`<p class="muted" style="font-size:var(--fs-sm)">Project actions stay disabled until the Rust backend answers.</p>`
            : ""}
        </section>

        <div class="nextsteps rise d4" aria-label="After entering the workspace">
          <div class="nextstep">
            <strong>Import a binary</strong>
            <span>Use Browse, paste a path, or drop a file anywhere in the live workspace. Imports are loaded statically and never executed.</span>
          </div>
          <div class="nextstep">
            <strong>Analyze with AI and MCP</strong>
            <span>The right panel AI tab and the AI and MCP center view prepare bounded evidence from the selected binary.</span>
          </div>
          <div class="nextstep">
            <strong>Central Settings</strong>
            <span>Theme, density, panel layout, AI, and integrations for the whole application live in one Settings place.</span>
          </div>
        </div>

        <div class="capabilities">
          <section class="card rise d3">
            <h3>Optional AI provider</h3>
            <p>
              Provider setup is <span class="mono">not_assessed</span> by this
              build. Local reverse-engineering work does not depend on it.
            </p>
            <div class="actions">
              <button type="button" disabled title="Provider probe is not connected">
                Configure provider
              </button>
            </div>
          </section>
          <section class="card rise d4">
            <h3>Sample project</h3>
            <p>
              No bundled sample is attached to this build, so the sample
              action remains unavailable instead of inventing analysis data.
            </p>
            <div class="actions">
              <button type="button" disabled title="Sample project is unavailable">
                Load sample project
              </button>
            </div>
          </section>
        </div>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-onboarding-panel": RavelOnboardingPanel;
  }
}
