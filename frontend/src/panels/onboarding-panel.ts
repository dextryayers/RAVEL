/**
 * First-run onboarding surface (PHASE-14).
 *
 * It uses the real project commands and the Rust onboarding probe. Provider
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
  @state() private showCreateForm = false;
  @state() private createDir = "";
  @state() private createName = "";

  private unsubscribe: (() => void) | null = null;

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
      max-width: 980px;
      margin: 0 auto;
      padding: var(--sp-8) var(--sp-6);
    }
    .rise { animation: rise var(--dur-slow) var(--ease-out) both; }
    .d1 { animation-delay: 60ms; }
    .d2 { animation-delay: 140ms; }
    .d3 { animation-delay: 220ms; }
    header {
      display: flex;
      justify-content: space-between;
      align-items: center;
      gap: var(--sp-4);
      margin-bottom: var(--sp-6);
    }
    .brand-lockup {
      display: flex;
      align-items: center;
      gap: var(--sp-3);
    }
    .brand-logo {
      width: 46px;
      height: 46px;
      border-radius: 12px;
      border: 1px solid var(--border-strong);
      box-shadow: var(--shadow-card);
    }
    .brand-sub {
      color: var(--text-3);
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      letter-spacing: 0.14em;
      text-transform: uppercase;
      margin-top: 3px;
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
      grid-template-columns: minmax(0, 1.35fr) minmax(280px, .65fr);
      gap: var(--sp-4);
      align-items: start;
    }
    .card {
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-1);
      padding: var(--sp-5);
      transition:
        transform var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        box-shadow var(--dur-fast) var(--ease-out);
    }
    .card:hover {
      border-color: var(--border-strong);
    }
    .card + .card { margin-top: var(--sp-4); }
    .card p { margin: var(--sp-2) 0 0; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.55; }
    .rail {
      border: 1px solid var(--accent-dim);
      border-left: 3px solid var(--accent);
      border-radius: var(--r-control);
      background: var(--accent-wash);
      padding: var(--sp-4);
    }
    .steps { display: grid; gap: var(--sp-3); margin-top: var(--sp-4); }
    .fact {
      display: grid;
      grid-template-columns: 150px 1fr;
      gap: var(--sp-3);
      padding: 10px 0;
      border-top: 1px solid var(--border);
      font-size: var(--fs-sm);
    }
    .fact dt { color: var(--text-3); font: var(--fs-xs) var(--font-mono); text-transform: uppercase; }
    .fact dd { margin: 0; overflow-wrap: anywhere; }
    .actions { display: flex; flex-wrap: wrap; gap: var(--sp-2); margin-top: var(--sp-4); }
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
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out);
    }
    button:hover:not(:disabled) { border-color: var(--accent-dim); background: var(--bg-3); }
    button:focus-visible, input:focus-visible { outline: var(--focus-ring); outline-offset: 2px; }
    button:disabled { cursor: not-allowed; opacity: .55; }
    button.primary {
      background: var(--accent);
      border-color: var(--accent);
      color: var(--on-accent);
    }
    button.primary:hover:not(:disabled) { background: var(--accent-strong); border-color: var(--accent-strong); }
    form { display: grid; gap: var(--sp-3); margin-top: var(--sp-4); }
    label { display: grid; gap: 6px; color: var(--text-2); font-size: var(--fs-sm); font-weight: 600; }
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
    .error { border-left: 3px solid var(--err); background: var(--bg-2); padding: var(--sp-3); }
    .error p { margin: 4px 0 0; }
    .mono { font-family: var(--font-mono); }
    .muted { color: var(--text-2); }
    @media (max-width: 820px) {
      .wrap { padding: var(--sp-4); }
      header { display: block; }
      .badge { display: inline-block; margin-top: var(--sp-3); }
      .layout { grid-template-columns: 1fr; }
      .fact { grid-template-columns: 1fr; gap: 4px; }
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
    this.showCreateForm = false;
    uiStore.log("onboarding", "ok", `Project created: ${result.value.name}`);
    await this.load();
  }

  private async openProject(): Promise<void> {
    this.busy = true;
    this.error = null;
    try {
      const picked = await ipc.pickProjectDir();
      if (picked === null) return;
      const result = await projectStore.open(picked);
      if (!result.ok) {
        this.error = result.error;
        uiStore.log("onboarding", "error", result.error.message);
        return;
      }
      uiStore.log("onboarding", "ok", `Project opened: ${result.value.name}`);
      await this.load();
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
      <dl style="margin:0">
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
            <img class="brand-logo" src="/logo.png" alt="" width="46" height="46" />
            <div>
              <h2>Set up your workspace</h2>
              <div class="brand-sub">RAVEL · First run</div>
            </div>
          </div>
          <span class="badge">${this.loading ? "checking backend" : this.backendAvailable ? "backend connected" : "backend unavailable"}</span>
        </header>

        ${this.error !== null
          ? html`
              <section class="card error" role="alert">
                <h3>Backend action failed</h3>
                <p>${this.error.message}</p>
                ${this.error.hint !== undefined ? html`<p>${this.error.hint}</p>` : ""}
              </section>
            `
          : ""}

        <div class="layout">
          <main>
            <section class="card rise d1">
              <div class="rail">
                <h3>Start with a project</h3>
                <p>
                  ${this.status?.next_step ??
                  "Connect the desktop backend to inspect the current project state."}
                </p>
              </div>
              <div class="steps">
                ${this.renderFacts()}
              </div>
              <div class="actions">
                <button
                  type="button"
                  ?disabled=${!canUseBackend}
                  aria-pressed=${this.showCreateForm ? "true" : "false"}
                  @click=${() => {
                    this.showCreateForm = !this.showCreateForm;
                  }}
                >
                  Create project
                </button>
                <button type="button" ?disabled=${!canUseBackend} @click=${this.openProject}>
                  Open project
                </button>
                <button
                  type="button"
                  ?disabled=${this.projectState.project === null}
                  @click=${this.openOverview}
                >
                  Open overview
                </button>
                <button type="button" @click=${this.load} ?disabled=${this.loading}>Refresh status</button>
              </div>
              ${!this.backendAvailable
                ? html`<p>Project actions stay disabled until the Rust backend answers.</p>`
                : ""}
            </section>

            ${this.showCreateForm
              ? html`
                  <form class="card" @submit=${this.createProject}>
                    <h3>Create project</h3>
                    <label>
                      Project directory
                      <input
                        required
                        .value=${this.createDir}
                        @input=${(event: Event) => {
                          this.createDir = (event.target as HTMLInputElement).value;
                        }}
                        placeholder="/path/to/project"
                      />
                    </label>
                    <button type="button" @click=${this.pickCreateDir}>Choose directory</button>
                    <label>
                      Project name
                      <input
                        required
                        .value=${this.createName}
                        @input=${(event: Event) => {
                          this.createName = (event.target as HTMLInputElement).value;
                        }}
                        placeholder="Analysis project"
                      />
                    </label>
                    <button type="submit" class="primary" ?disabled=${this.busy}>
                      ${this.busy ? "Creating…" : "Create and open"}
                    </button>
                  </form>
                `
              : ""}
          </main>

          <aside>
            <section class="card rise d2">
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
            <section class="card rise d3">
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
          </aside>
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
