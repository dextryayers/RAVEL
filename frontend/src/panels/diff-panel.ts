/**
 * Structural binary diff surface (PHASE-11).
 *
 * The diff engine is implemented in Rust, but no desktop IPC endpoint exists
 * yet. This panel therefore exposes the workflow and its evidence contract
 * without inventing a comparison result.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { uiStore } from "../stores/ui-store.js";

@customElement("ravel-diff-panel")
export class RavelDiffPanel extends LitElement {
  @state() private leftImage = "";
  @state() private rightImage = "";
  @state() private hasAttempted = false;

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
    .wrap { max-width: 1120px; margin: 0 auto; padding: var(--sp-6); }
    header {
      display: flex;
      justify-content: space-between;
      align-items: flex-start;
      gap: var(--sp-4);
      margin-bottom: var(--sp-5);
    }
    .eyebrow {
      margin: 0 0 var(--sp-2);
      color: var(--accent);
      font: 600 var(--fs-xs) var(--font-mono);
      letter-spacing: .08em;
      text-transform: uppercase;
    }
    h2, h3 { margin: 0; }
    h2 { font-size: 18px; }
    h3 { font-size: 13px; }
    .badge {
      border: 1px solid var(--border);
      border-radius: 999px;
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
    .form {
      display: grid;
      grid-template-columns: 1fr 1fr auto;
      gap: var(--sp-3);
      align-items: end;
      margin-top: var(--sp-4);
    }
    label {
      display: grid;
      gap: 6px;
      color: var(--text-3);
      font: 600 var(--fs-xs) var(--font-mono);
      letter-spacing: .04em;
      text-transform: uppercase;
    }
    input {
      width: 100%;
      min-height: var(--control-h);
      box-sizing: border-box;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-0);
      color: var(--text-1);
      padding: 0 10px;
      font: var(--fs-sm) var(--font-mono);
    }
    input:focus-visible, button:focus-visible {
      outline: var(--focus-ring);
      outline-offset: 2px;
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
      white-space: nowrap;
    }
    button:hover:not(:disabled) { border-color: var(--accent-dim); background: var(--accent-wash); }
    button:disabled { cursor: not-allowed; opacity: .55; }
    .empty {
      display: grid;
      place-items: center;
      min-height: 250px;
      margin-top: var(--sp-4);
      border: 1px dashed var(--border-strong);
      border-radius: var(--r-control);
      color: var(--text-2);
      text-align: center;
      padding: var(--sp-5);
    }
    .empty strong { display: block; color: var(--text-1); }
    .empty p { max-width: 440px; }
    .notice {
      border-left: 3px solid var(--accent);
      background: var(--accent-wash);
      padding: var(--sp-3);
    }
    .notice p { margin: 4px 0 0; }
    .checks { margin: var(--sp-3) 0 0; padding: 0; list-style: none; }
    .checks li {
      display: flex;
      justify-content: space-between;
      gap: var(--sp-3);
      padding: 10px 0;
      border-top: 1px solid var(--border);
      color: var(--text-2);
      font-size: var(--fs-sm);
    }
    .checks li span:last-child { color: var(--text-3); font-family: var(--font-mono); }
    .caption { color: var(--text-3); font: var(--fs-xs) var(--font-mono); }
    @media (max-width: 800px) {
      .wrap { padding: var(--sp-4); }
      .layout { grid-template-columns: 1fr; }
      .form { grid-template-columns: 1fr; }
      header { display: block; }
      .badge { display: inline-block; margin-top: var(--sp-3); }
    }
  `;

  private requestDiff(): void {
    this.hasAttempted = true;
    uiStore.log(
      "binary.diff",
      "info",
      "Diff was not started: desktop IPC endpoint is not connected",
    );
  }

  override render(): TemplateResult {
    const left = this.leftImage.trim();
    const right = this.rightImage.trim();
    const canPrepare = left !== "" && right !== "" && left !== right;
    const prepareHint = left === "" || right === ""
      ? "Enter both image IDs to prepare a diff."
      : left === right
        ? "Left and right must be different images."
        : "Ready to prepare. The desktop IPC endpoint is not connected yet, so no result will be fabricated.";
    return html`
      <div class="wrap">
        <header>
          <div>
            <p class="eyebrow">PLAN-1 PHASE-16 · structural analysis</p>
            <h2>Binary diff</h2>
          </div>
          <span class="badge">No comparison loaded</span>
        </header>
        <div class="layout">
          <main class="card">
            <h3>Compare analysis snapshots</h3>
            <p>Function matching uses entry RVA first, then exact bounded fingerprints. CFG changes are reported as structural observations, never as semantic equivalence.</p>
            <form class="form" @submit=${(event: Event) => { event.preventDefault(); if (canPrepare) this.requestDiff(); }}>
              <label>Left image ID
                <input
                  aria-label="Left image ID"
                  placeholder="UUID or imported image id"
                  .value=${this.leftImage}
                  @input=${(event: Event) => { this.leftImage = (event.target as HTMLInputElement).value; }}
                />
              </label>
              <label>Right image ID
                <input
                  aria-label="Right image ID"
                  placeholder="UUID or imported image id"
                  .value=${this.rightImage}
                  @input=${(event: Event) => { this.rightImage = (event.target as HTMLInputElement).value; }}
                />
              </label>
              <button type="submit" ?disabled=${!canPrepare} aria-describedby="diff-hint">Prepare diff</button>
            </form>
            <p class="caption" id="diff-hint" role="status">${prepareHint}</p>
            <div class="empty" aria-live="polite">
              <div>
                <strong>${this.hasAttempted ? "Diff backend unavailable" : "Select two imported images"}</strong>
                <p>${this.hasAttempted
                  ? "The request was not converted into a result. No function, CFG, similarity, or change claim is available."
                  : "A result will appear here only after both image snapshots are loaded and the Rust diff service returns a verified report."}</p>
              </div>
            </div>
          </main>
          <aside>
            <section class="card notice">
              <h3>Evidence contract</h3>
              <p>Every row will retain source image IDs, entry RVAs, algorithm revision, and truncation state.</p>
            </section>
            <section class="card">
              <h3>Planned views</h3>
              <ul class="checks">
                <li><span>Function changes</span><span>pending</span></li>
                <li><span>CFG edge changes</span><span>pending</span></li>
                <li><span>Relocations</span><span>pending</span></li>
                <li><span>Semantic similarity</span><span>research-only</span></li>
              </ul>
              <p class="caption">No semantic score is fabricated before a corpus-backed implementation exists.</p>
            </section>
          </aside>
        </div>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-diff-panel": RavelDiffPanel;
  }
}
