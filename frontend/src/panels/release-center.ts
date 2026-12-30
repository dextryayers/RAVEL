/**
 * Release Center surface (PHASE-14).
 *
 * This panel renders only the backend release snapshot. When no verified
 * artifact or gate evidence is attached, promotion and update actions stay
 * disabled and the unavailable state is stated in text.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import type { ApiError, ReleaseStatusDto } from "../contracts/dto.js";
import { IpcError, ipc } from "../services/ipc-client.js";
import { uiStore } from "../stores/ui-store.js";

function toError(error: unknown): ApiError {
  if (error instanceof IpcError) return error.api;
  return {
    code: "INTERNAL",
    message: error instanceof Error ? error.message : "Release status could not be loaded.",
    retryable: false,
    hint: "Open the desktop app and retry from this panel.",
  };
}

@customElement("ravel-release-center")
export class RavelReleaseCenter extends LitElement {
  @state() private status: ReleaseStatusDto | null = null;
  @state() private loading = false;
  @state() private error: ApiError | null = null;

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
    .summary {
      display: grid;
      grid-template-columns: 2fr 1fr 1fr 1fr;
      border: 1px solid var(--border);
      border-radius: var(--r-dialog);
      background: var(--bg-1);
      overflow: hidden;
    }
    .summary-item { min-width: 0; padding: var(--sp-4); }
    .summary-item + .summary-item { border-left: 1px solid var(--border); }
    .label {
      color: var(--text-3);
      font: var(--fs-xs) var(--font-mono);
      text-transform: uppercase;
    }
    .value { margin-top: var(--sp-2); font: 600 15px var(--font-mono); overflow-wrap: anywhere; }
    .note { margin-top: 6px; color: var(--text-3); font-size: var(--fs-xs); line-height: 1.45; }
    .panel {
      margin-top: var(--sp-4);
      border: 1px solid var(--border);
      border-radius: var(--r-dialog);
      background: var(--bg-1);
      padding: var(--sp-4);
    }
    .rail { border-left: 3px solid var(--warn); background: var(--accent-wash); padding: var(--sp-3); }
    .rail p, .panel p { margin: var(--sp-2) 0 0; color: var(--text-2); font-size: var(--fs-sm); line-height: 1.55; }
    table { width: 100%; border-collapse: collapse; margin-top: var(--sp-3); font-size: var(--fs-sm); }
    th, td { padding: 10px 8px; border-top: 1px solid var(--border); text-align: left; vertical-align: top; }
    th { color: var(--text-3); font: 600 var(--fs-xs) var(--font-mono); text-transform: uppercase; }
    .state {
      display: inline-block;
      border: 1px solid var(--border-strong);
      border-radius: var(--r-control);
      padding: 3px 8px;
      color: var(--text-2);
      font: var(--fs-xs) var(--font-mono);
      white-space: nowrap;
    }
    .state.passed { border-color: var(--ok); color: var(--ok); }
    .state.failed { border-color: var(--err); color: var(--err); }
    .state.waived { border-color: var(--warn); color: var(--warn); }
    .mono { font-family: var(--font-mono); }
    .muted { color: var(--text-2); }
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
    }
    button:hover:not(:disabled) { border-color: var(--accent-dim); background: var(--accent-wash); }
    button:focus-visible { outline: var(--focus-ring); outline-offset: 2px; }
    button:disabled { cursor: not-allowed; opacity: .55; }
    .error { border-left: 3px solid var(--err); background: var(--bg-2); padding: var(--sp-3); }
    .error p { margin: 4px 0 0; }
    @media (max-width: 860px) {
      .wrap { padding: var(--sp-4); }
      header { display: block; }
      .badge { display: inline-block; margin-top: var(--sp-3); }
      .summary { grid-template-columns: 1fr 1fr; }
      .summary-item:nth-child(3) { border-left: 0; border-top: 1px solid var(--border); }
      .summary-item:nth-child(4) { border-top: 1px solid var(--border); }
      .table-scroll { overflow-x: auto; }
      table { min-width: 620px; }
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
    void this.load();
  }

  private async load(): Promise<void> {
    this.loading = true;
    this.error = null;
    try {
      const status = await ipc.releaseStatus();
      this.status = status;
      uiStore.log(
        "release.center",
        status.promotion_status === "unavailable" ? "info" : "ok",
        `Release snapshot loaded: promotion=${status.promotion_status}, artifacts=${status.artifact_count}`,
      );
    } catch (error) {
      this.status = null;
      this.error = toError(error);
      uiStore.log("release.center", "error", this.error.message);
    } finally {
      this.loading = false;
    }
  }

  private promotionDisabledReason(): string {
    if (this.error !== null) return "Backend evidence could not be loaded.";
    if (this.status === null) return "No release snapshot is loaded.";
    if (this.status.artifact_count === 0) {
      return "No artifact is attached to this snapshot.";
    }
    if (this.status.promotion_status !== "passed" && this.status.promotion_status !== "waived") {
      return `Promotion state is ${this.status.promotion_status}.`;
    }
    return "Promotion requires the signed release pipeline.";
  }

  private renderGates(): TemplateResult {
    if (this.status === null) {
      return html`<p>${this.loading ? "Loading release evidence…" : "No gate evidence is loaded."}</p>`;
    }
    return html`
      <div class="table-scroll">
        <table>
          <thead>
            <tr><th>Gate</th><th>Required</th><th>Status</th><th>Evidence</th><th>Waiver</th></tr>
          </thead>
          <tbody>
            ${this.status.gates.map(
              (gate) => html`
                <tr>
                  <td class="mono">${gate.id}</td>
                  <td>${gate.mandatory ? "mandatory" : "optional"}</td>
                  <td><span class="state ${gate.status}">${gate.status}</span></td>
                  <td class="muted">${gate.evidence.length > 0 ? gate.evidence.join("\n") : "none attached"}</td>
                  <td>${gate.waiver_present ? "waiver attached" : "none"}</td>
                </tr>
              `,
            )}
          </tbody>
        </table>
      </div>
    `;
  }

  override render(): TemplateResult {
    const status = this.status;
    const promotionReason = this.promotionDisabledReason();
    return html`
      <div class="wrap" aria-busy=${this.loading ? "true" : "false"}>
        <header>
          <div>
            <h2>Release center</h2>
          </div>
          <span class="badge">${status === null ? "no snapshot" : `api ${status.api_version}`}</span>
        </header>

        ${this.error !== null
          ? html`
              <section class="panel error" role="alert">
                <h3>Release evidence unavailable</h3>
                <p>${this.error.message}</p>
                ${this.error.hint !== undefined ? html`<p>${this.error.hint}</p>` : ""}
              </section>
            `
          : ""}

        <section class="summary" aria-label="Release snapshot summary">
          <div class="summary-item">
            <div class="label">Promotion</div>
            <div class="value">${status?.promotion_status ?? "unavailable"}</div>
            <div class="note">${status?.disclosure ?? "No backend snapshot has been loaded."}</div>
          </div>
          <div class="summary-item">
            <div class="label">Channel</div>
            <div class="value">${status?.channel ?? "unassigned"}</div>
            <div class="note">Assigned by the release runner.</div>
          </div>
          <div class="summary-item">
            <div class="label">Artifacts</div>
            <div class="value">${status?.artifact_count ?? 0}</div>
            <div class="note">Attached to this snapshot.</div>
          </div>
          <div class="summary-item">
            <div class="label">App version</div>
            <div class="value">${status?.app_version ?? "unknown"}</div>
            <div class="note">From the connected Rust service.</div>
          </div>
        </section>

        <section class="panel">
          <div class="rail">
            <h3>Verification rail</h3>
            <p>
              A gate becomes passed only when signed artifact evidence and the
              corresponding CI probe are attached. Absence of evidence remains
              unavailable and blocks promotion.
            </p>
          </div>
          ${this.renderGates()}
          <div class="actions">
            <button type="button" @click=${this.load} ?disabled=${this.loading}>
              ${this.loading ? "Refreshing…" : "Refresh evidence"}
            </button>
            <button
              type="button"
              disabled
              aria-describedby="promotion-reason"
              title=${promotionReason}
            >
              Promote release
            </button>
            <button type="button" disabled title="Updater transport is not connected to this build">
              Download signed update
            </button>
            <button type="button" disabled title="Rollback requires a verified previous artifact">
              Roll back
            </button>
          </div>
          <p id="promotion-reason">Promotion unavailable: ${promotionReason}</p>
        </section>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-release-center": RavelReleaseCenter;
  }
}
