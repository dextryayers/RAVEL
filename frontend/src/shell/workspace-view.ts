/**
 * Dock-like workspace host for the Lit shell.
 *
 * Panel composition lives in this single bounded component so tab
 * selection and close behaviour stay keyboard-visible, while panel
 * state is owned by `workspaceStore`.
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
import "../panels/settings-center.js";
import {
  workspaceStore,
  type WorkspaceState,
  type WorkspaceTab,
  type WorkspaceViewId,
} from "../stores/workspace-store.js";

const TAB_ICON_PATHS: Record<string, string> = {
  grid: '<rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/>',
  code: '<path d="M8 8 3.5 12 8 16"/><path d="m16 8 4.5 4L16 16"/><path d="M13.5 5l-3 14"/>',
  braces: '<path d="M8.5 4.5c-1.8 0-2.5 1-2.5 2.5v3c0 1-.4 1.8-1.2 2 .8.2 1.2 1 1.2 2v3c0 1.5.7 2.5 2.5 2.5M15.5 4.5c1.8 0 2.5 1 2.5 2.5v3c0 1 .4 1.8 1.2 2-.8.2-1.2 1-1.2 2v3c0 1.5-.7 2.5-2.5 2.5"/>',
  graph: '<circle cx="6" cy="6" r="2.5"/><circle cx="18" cy="8" r="2.5"/><circle cx="9" cy="18" r="2.5"/><path d="M8.2 7.2 15.6 7.8M7 8.3l1.3 7M16.4 10.1 11.1 16.3"/>',
  spark: '<path d="M12 3.5 13.8 10l6.5 2-6.5 2L12 20.5 10.2 14l-6.5-2 6.5-2z"/>',
  plug: '<path d="M9 3.5V8M15 3.5V8M6.5 8h11v3a5.5 5.5 0 0 1-11 0zM12 16.5V21"/>',
  debug: '<path d="m7 4.8 12 7.2-12 7.2z"/>',
  diff: '<path d="M8 4v16M16 4v16"/><path d="M4 9.5h4M4 14.5h4M16 8h4M16 13h4"/>',
  shield: '<path d="M12 3.5 5 6v5c0 4.5 3 7.7 7 9.5 4-1.8 7-5 7-9.5V6z"/><path d="m9 11.8 2.2 2.2 4-4.2"/>',
  puzzle: '<path d="M10 4.5a2.5 2.5 0 1 1 5 0v1h3A1.5 1.5 0 0 1 19.5 7v3h-1a2.5 2.5 0 1 0 0 5h1v3.5a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 18.5V15h1a2.5 2.5 0 1 0 0-5h-1V7A1.5 1.5 0 0 1 6 5.5h4z"/>',
  pulse: '<path d="M3 12h4l2.5-6 4 12 2.5-6h5"/>',
  seal: '<circle cx="12" cy="12" r="8.5"/><path d="m8.3 12.3 2.5 2.5 4.9-5.1"/>',
  compass: '<circle cx="12" cy="12" r="9"/><path d="m15.5 8.5-2 5-5 2 2-5z"/>',
  archive: '<rect x="3.5" y="4" width="17" height="4.5" rx="1"/><path d="M5.5 8.5v9A1.5 1.5 0 0 0 7 19h10a1.5 1.5 0 0 0 1.5-1.5v-9"/><path d="M10 12.5h4"/>',
  gear: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>',
};

@customElement("ravel-workspace-view")
export class RavelWorkspaceView extends LitElement {
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  private unsubscribe: (() => void) | null = null;

  static override styles = css`
    @keyframes view-in {
      from {
        opacity: 0;
        transform: translateY(8px) scale(0.997);
      }
      to {
        opacity: 1;
        transform: translateY(0) scale(1);
      }
    }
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
      align-items: center;
      gap: 6px;
      min-height: var(--tab-h);
      padding: 7px 10px;
      overflow-x: auto;
      border-bottom: 1px solid var(--border);
      background: var(--bg-1);
      scrollbar-width: none;
    }
    .tabs::-webkit-scrollbar { display: none; }
    .tab-shell {
      display: flex;
      align-items: center;
      flex: none;
      border-radius: var(--r-control);
      transition: background var(--dur-fast) var(--ease-out);
    }
    .tab-shell:hover {
      background: var(--hover-bg);
    }
    .tab-shell:has(.tab.active) {
      background: var(--active-bg);
      box-shadow: inset 0 0 0 1px var(--accent-dim);
    }
    .tab {
      display: inline-flex;
      align-items: center;
      gap: var(--sp-2);
      min-width: 108px;
      min-height: 30px;
      padding: 0 4px 0 var(--sp-2);
      border: 0;
      border-radius: var(--r-control);
      background: transparent;
      color: var(--text-2);
      cursor: pointer;
      white-space: nowrap;
      text-align: left;
      position: relative;
      font-weight: 550;
      transition:
        transform var(--dur-fast) var(--ease-out),
        color var(--dur-fast) var(--ease-out),
        background var(--dur-fast) var(--ease-out);
    }
    .tab::after {
      content: "";
      position: absolute;
      left: var(--sp-2);
      right: 6px;
      bottom: 3px;
      height: 2px;
      border-radius: 1px;
      background: var(--accent);
      transform: scaleX(0);
      transform-origin: left center;
      transition: transform var(--dur-normal) var(--ease-spring);
    }
    .tab:hover { transform: translateY(-1px); color: var(--text-1); }
    .tab:active { transform: translateY(0); }
    .tab.active {
      color: var(--accent-strong);
    }
    .tab.active::after {
      transform: scaleX(1);
    }
    .tab:focus-visible, .close:focus-visible {
      outline: var(--focus-ring);
      outline-offset: -1px;
    }
    .icon {
      display: inline-grid;
      width: 17px;
      height: 17px;
      place-items: center;
      color: var(--text-3);
      flex: none;
    }
    .tab.active .icon {
      color: var(--accent-strong);
    }
    .icon-hex {
      font: 700 10px var(--font-mono);
      letter-spacing: 0.02em;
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
      border-radius: 5px;
      background: transparent;
      color: var(--text-3);
      cursor: pointer;
      font-size: 15px;
      line-height: 1;
      transition:
        background var(--dur-fast) var(--ease-out),
        color var(--dur-fast) var(--ease-out);
    }
    .close:hover { background: var(--bg-3); color: var(--text-1); }
    .content { flex: 1; min-width: 0; min-height: 0; display: flex; }
    .content > * {
      flex: 1;
      min-width: 0;
      min-height: 0;
      animation: view-in var(--dur-normal) var(--ease-out) both;
    }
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
    return tab.id === "overview" ? "Project live" : tab.label;
  }

  private iconFor(tab: WorkspaceTab): TemplateResult {
    if (tab.icon === "hex") {
      return html`<span class="icon-hex">0x</span>`;
    }
    const paths =
      TAB_ICON_PATHS[tab.icon] ?? '<circle cx="12" cy="12" r="3.5"/>';
    return html`<svg
      width="16"
      height="16"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.7"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
      focusable="false"
      .innerHTML=${paths}
    ></svg>`;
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
      case "settings":
        return html`<ravel-settings-center></ravel-settings-center>`;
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
