/**
 * `ravel-image-panel` — centre host for the selected image (PHASE-02).
 *
 * Renders real backend detail ONLY: metadata, sections, first pages of
 * symbols/strings with truncation honesty. Disassembly section arrives
 * with the PHASE-03 services (same panel, below the metadata).
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import {
  projectStore,
  type ProjectState,
} from "../stores/project-store.js";

function basename(path: string): string {
  const parts = path.split(/[\\/]/).filter((p) => p !== "");
  return parts[parts.length - 1] ?? path;
}

function permsText(perms: number): string {
  return `${perms & 1 ? "r" : "-"}${perms & 2 ? "w" : "-"}${perms & 4 ? "x" : "-"}`;
}

function sizeText(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KiB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}

@customElement("ravel-image-panel")
export class RavelImagePanel extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();

  private unsubscribe: (() => void) | null = null;

  static override styles = css`
    :host {
      display: flex;
      flex-direction: column;
      min-width: 0;
      min-height: 0;
      height: 100%;
      background: var(--bg-0);
      color: var(--text-1);
      overflow-y: auto;
    }
    .wrap {
      max-width: 880px;
      margin: 0 auto;
      padding: var(--sp-6);
      width: 100%;
    }
    h1 {
      margin: 0;
      font-size: 20px;
      font-weight: 650;
      overflow-wrap: anywhere;
    }
    .path {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      color: var(--text-3);
      overflow-wrap: anywhere;
      margin-top: 2px;
    }
    h2 {
      margin: var(--sp-6) 0 var(--sp-2);
      font-size: var(--fs-ui);
      font-weight: 600;
    }
    .card {
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-1);
      padding: var(--sp-4);
    }
    dl {
      display: grid;
      grid-template-columns: 150px 1fr;
      gap: 5px var(--sp-4);
      margin: 0;
      font-size: var(--fs-sm);
    }
    dt {
      color: var(--text-3);
    }
    dd {
      margin: 0;
      overflow-wrap: anywhere;
    }
    .mono {
      font-family: var(--font-mono);
      font-variant-numeric: tabular-nums;
    }
    .table-wrap {
      overflow-x: auto;
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      background: var(--bg-1);
    }
    table {
      border-collapse: collapse;
      width: 100%;
      font-size: var(--fs-sm);
    }
    th,
    td {
      padding: 4px var(--sp-3);
      text-align: left;
      border-bottom: 1px solid var(--border);
      white-space: nowrap;
    }
    th {
      color: var(--text-3);
      font-weight: 600;
      font-size: var(--fs-xs);
      text-transform: uppercase;
      letter-spacing: 0.05em;
    }
    tr:last-child td {
      border-bottom: none;
    }
    .note {
      color: var(--text-2);
      font-size: var(--fs-sm);
      margin-top: var(--sp-2);
    }
    .empty {
      color: var(--text-3);
      font-size: var(--fs-sm);
      padding: var(--sp-3);
      border: 1px dashed var(--border);
      border-radius: var(--r-panel);
    }
    .badge {
      font-family: var(--font-mono);
      font-size: var(--fs-xs);
      color: var(--text-2);
      border: 1px solid var(--border);
      border-radius: 8px;
      padding: 0 6px;
      margin-left: 6px;
    }
    .trunc {
      color: var(--text-3);
      font-size: var(--fs-xs);
      margin-top: var(--sp-2);
    }
    .string-text {
      max-width: 420px;
      overflow: hidden;
      text-overflow: ellipsis;
    }
  `;

  override connectedCallback(): void {
    super.connectedCallback();
    this.unsubscribe = projectStore.subscribe((s) => {
      this.projectState = s;
    });
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.unsubscribe?.();
    this.unsubscribe = null;
  }

  override render(): TemplateResult {
    const detail = this.projectState.imageDetail;
    if (detail === null) {
      return html`<div class="wrap">
        <div class="empty">No image selected.</div>
      </div>`;
    }
    const img = detail.image;
    return html`
      <div class="wrap">
        <h1>${basename(img.source_path)}</h1>
        <div class="path">${img.source_path}</div>

        <h2>Metadata</h2>
        <div class="card">
          <dl>
            <dt>Format / arch</dt>
            <dd>${img.format}${img.arch !== undefined ? ` · ${img.arch}` : ""}</dd>
            <dt>Entry RVA</dt>
            <dd class="mono">${img.entry_rva ?? "— (none in this format)"}</dd>
            <dt>Preferred base</dt>
            <dd class="mono">${img.preferred_base}</dd>
            <dt>Size</dt>
            <dd>${sizeText(img.size_bytes)}</dd>
            <dt>SHA-256</dt>
            <dd class="mono">${img.sha256}</dd>
            <dt>Counts</dt>
            <dd>
              ${img.sections_count} sections · ${img.symbols_count} symbols ·
              ${img.strings_count} strings
            </dd>
          </dl>
        </div>

        <h2>Sections</h2>
        ${detail.sections.length === 0
          ? html`<div class="empty">No sections recorded for this image.</div>`
          : html`<div class="table-wrap">
              <table aria-label="Sections">
                <thead>
                  <tr>
                    <th>Name</th><th>RVA</th><th>VSize</th><th>File</th><th>Perms</th><th>Kind</th>
                  </tr>
                </thead>
                <tbody>
                  ${detail.sections.map(
                    (s) => html`<tr>
                      <td class="mono">${s.name}</td>
                      <td class="mono">${s.rva}</td>
                      <td class="mono">${s.vsize}</td>
                      <td class="mono">${s.file_off} + ${s.file_size}</td>
                      <td class="mono" title=${s.executable ? "executable" : "not executable"}>${permsText(s.perms)}</td>
                      <td>${s.kind}</td>
                    </tr>`,
                  )}
                </tbody>
              </table>
            </div>`}

        <h2>Symbols</h2>
        ${detail.symbols.length === 0
          ? html`<div class="empty">No symbols recorded (stripped binaries expose imports only).</div>`
          : html`<div class="table-wrap">
              <table aria-label="Symbols">
                <thead>
                  <tr>
                    <th>Name</th><th>Binding</th><th>RVA</th><th>Confidence</th>
                  </tr>
                </thead>
                <tbody>
                  ${detail.symbols.map(
                    (s) => html`<tr title=${s.rationale}>
                      <td class="mono">${s.demangled ?? s.name}</td>
                      <td>${s.binding}<span class="badge">${s.kind}</span></td>
                      <td class="mono">${s.rva ?? "—"}</td>
                      <td>${s.confidence}</td>
                    </tr>`,
                  )}
                </tbody>
              </table>
            </div>
            ${detail.symbols_truncated
              ? html`<div class="trunc">
                  Showing first ${detail.symbols.length} of ${detail.symbols_total} symbols (paging/search lands in PHASE-04).
                </div>`
              : ""}`}

        <h2>Strings</h2>
        ${detail.strings.length === 0
          ? html`<div class="empty">No strings extracted (min length 4).</div>`
          : html`<div class="table-wrap">
              <table aria-label="Strings">
                <thead>
                  <tr><th>RVA</th><th>Text</th><th>Encoding</th><th>Entropy</th></tr>
                </thead>
                <tbody>
                  ${detail.strings.map(
                    (s) => html`<tr>
                      <td class="mono">${s.rva}</td>
                      <td class="mono string-text" title=${s.text}>${s.text}</td>
                      <td>${s.encoding}</td>
                      <td class="mono">${s.entropy.toFixed(2)}</td>
                    </tr>`,
                  )}
                </tbody>
              </table>
            </div>
            ${detail.strings_truncated
              ? html`<div class="trunc">
                  Showing first ${detail.strings.length} of ${detail.strings_total} strings (paging/search lands in PHASE-04).
                </div>`
              : ""}`}
        <p class="note">
          Parsed statically — nothing was executed. Function discovery and
          disassembly arrive in PHASE-03 below this inspector.
        </p>
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-image-panel": RavelImagePanel;
  }
}
