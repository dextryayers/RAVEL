/**
 * Dock-like workspace host for the Lit shell.
 *
 * It keeps panel composition in a single bounded component so tab selection
 * and close behaviour are keyboard-visible, while the actual panel state is
 * owned by `workspaceStore`.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import "../panels/assembly-view.js";
import "../panels/centre-panel.js";
import "../panels/graph-view.js";
import "../panels/hex-view.js";
import "../panels/pseudocode-view.js";
import "../panels/ai-panel.js";
import "../panels/mcp-monitor.js";
import "../panels/debugger-panel.js";
import "../panels/diff-panel.js";
import "../panels/intelligence-panel.js";
import "../panels/plugin-manager.js";
import "../panels/engineering-health.js";
import "../panels/release-center.js";
import "../panels/onboarding-panel.js";
import "../panels/evidence-cabinet.js";
import {
  workspaceStore,
  type WorkspaceState,
  type WorkspaceTab,
  type WorkspaceViewId,
} from "../stores/workspace-store.js";

@customElement("ravel-workspace-view")
export class RavelWorkspaceView extends LitElement {
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  private unsubscribe: (() => void) | null = null;

  static override styles = css`
    :host {
      display: flex;
      flex-direction: column;
      min-width: 0;
      min-height: 0;
      height: 100%;
      background: var(--bg-0);
    }
    .tabs {
      display: flex;
      align-items: stretch;
      min-height: 38px;
      overflow-x: auto;
      border-bottom: 1px solid var(--border);
      background: var(--bg-1);
      scrollbar-width: none;
    }
    .tabs::-webkit-scrollbar { display: none; }
    .tab-shell {
      display: flex;
      align-items: stretch;
      border-right: 1px solid var(--border);
    }
    .tab {
      display: inline-flex;
      align-items: center;
      gap: var(--sp-2);
      min-width: 116px;
      min-height: 38px;
      padding: 0 var(--sp-3);
      border: 0;
      border-bottom: 2px solid transparent;
      background: transparent;
      color: var(--text-2);
      cursor: pointer;
      white-space: nowrap;
      text-align: left;
    }
    .tab:hover { background: var(--bg-2); color: var(--text-1); }
    .tab.active {
      border-bottom-color: var(--accent);
      background: var(--bg-0);
      color: var(--text-1);
    }
    .tab:focus-visible, .close:focus-visible {
      outline: var(--focus-ring);
      outline-offset: -2px;
    }
    .icon {
      display: inline-grid;
      width: 18px;
      height: 18px;
      place-items: center;
      border: 1px solid currentColor;
      border-radius: 4px;
      color: var(--accent);
      font: 9px var(--font-mono);
      opacity: .85;
    }
    .label { overflow: hidden; text-overflow: ellipsis; }
    .close {
      display: inline-grid;
      width: 20px;
      height: 20px;
      align-self: center;
      margin-right: 6px;
      place-items: center;
      border: 0;
      border-radius: 4px;
      background: transparent;
      color: var(--text-3);
      cursor: pointer;
      font-size: 16px;
      line-height: 1;
    }
    .close:hover { background: var(--bg-2); color: var(--text-1); }
    .content { flex: 1; min-width: 0; min-height: 0; display: flex; }
    .content > * { flex: 1; min-width: 0; min-height: 0; }
  `;

  override connectedCallback(): void {
    super.connectedCallback();
    this.unsubscribe = workspaceStore.subscribe((state) => {
      this.workspaceState = state;
    });
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.unsubscribe?.();
    this.unsubscribe = null;
  }

  private tabLabel(tab: WorkspaceTab): string {
    return tab.id === "overview" ? "Project overview" : tab.label;
  }

  private iconFor(tab: WorkspaceTab): string {
    const icons: Record<string, string> = {
      grid: "••",
      code: "</>",
      braces: "{}",
      hex: "0x",
      graph: "↗",
      seal: "✓",
      compass: "◎",
      archive: "▦",
    };
    return icons[tab.icon] ?? "·";
  }

  private renderView(view: WorkspaceViewId): TemplateResult {
    switch (view) {
      case "assembly":
        return html`<ravel-assembly-view></ravel-assembly-view>`;
      case "pseudocode":
        return html`<ravel-pseudocode-view></ravel-pseudocode-view>`;
      case "hex":
        return html`<ravel-hex-view></ravel-hex-view>`;
      case "graph":
        return html`<ravel-graph-view></ravel-graph-view>`;
      case "ai":
        return html`<ravel-ai-panel></ravel-ai-panel>`;
      case "mcp":
        return html`<ravel-mcp-monitor></ravel-mcp-monitor>`;
      case "debugger":
        return html`<ravel-debugger-panel></ravel-debugger-panel>`;
      case "diff":
        return html`<ravel-diff-panel></ravel-diff-panel>`;
      case "intelligence":
        return html`<ravel-intelligence-panel></ravel-intelligence-panel>`;
      case "plugins":
        return html`<ravel-plugin-manager></ravel-plugin-manager>`;
      case "health":
        return html`<ravel-engineering-health></ravel-engineering-health>`;
      case "release":
        return html`<ravel-release-center></ravel-release-center>`;
      case "onboarding":
        return html`<ravel-onboarding-panel></ravel-onboarding-panel>`;
      case "evidence":
        return html`<ravel-evidence-cabinet></ravel-evidence-cabinet>`;
      case "overview":
      default:
        return html`<ravel-centre-panel></ravel-centre-panel>`;
    }
  }

  override render(): TemplateResult {
    return html`
      <nav class="tabs" aria-label="Workspace views" @keydown=${this.onTabKeyDown}>
        ${this.workspaceState.tabs.map((tab) => html`
          <div class="tab-shell">
            <button
              class="tab ${tab.id === this.workspaceState.activeView ? "active" : ""}"
              type="button"
              role="tab"
              aria-selected=${tab.id === this.workspaceState.activeView ? "true" : "false"}
              aria-controls="workspace-content"
              data-view=${tab.id}
              @click=${() => workspaceStore.setActiveView(tab.id)}
            >
              <span class="icon" aria-hidden="true">${this.iconFor(tab)}</span>
              <span class="label">${this.tabLabel(tab)}</span>
            </button>
            ${tab.closable
              ? html`<button
                  class="close"
                  type="button"
                  aria-label=${`Close ${tab.label} view`}
                  @click=${() => workspaceStore.closeView(tab.id)}
                >×</button>`
              : ""}
          </div>
        `)}
      </nav>
      <main id="workspace-content" class="content" role="tabpanel" aria-label="Active workspace view">
        ${this.renderView(this.workspaceState.activeView)}
      </main>
    `;
  }

  private onTabKeyDown = (event: KeyboardEvent): void => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    const tabs = this.workspaceState.tabs;
    const current = tabs.findIndex((tab) => tab.id === this.workspaceState.activeView);
    if (current < 0) return;
    event.preventDefault();
    const offset = event.key === "ArrowRight" ? 1 : -1;
    const next = tabs[(current + offset + tabs.length) % tabs.length];
    if (next !== undefined) workspaceStore.setActiveView(next.id);
    queueMicrotask(() => {
      this.renderRoot.querySelector<HTMLButtonElement>(`.tab[data-view="${next?.id ?? ""}"]`)?.focus();
    });
  };
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-workspace-view": RavelWorkspaceView;
  }
}
