/**
 * Keyboard-first command palette (TASK-06.03.004, UI part 5 polish).
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { projectStore } from "../stores/project-store.js";
import {
  workspaceStore,
  type WorkspaceState,
  type WorkspaceViewId,
} from "../stores/workspace-store.js";
import { uiStore } from "../stores/ui-store.js";

interface PaletteCommand {
  id: string;
  label: string;
  hint: string;
  view?: WorkspaceViewId;
  run: () => void;
}

@customElement("ravel-command-palette")
export class RavelCommandPalette extends LitElement {
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  @state() private projectOpen = projectStore.getState().project !== null;
  @state() private selectedIndex = 0;
  private unsubscribes: Array<() => void> = [];

  static override styles = css`
    @keyframes palette-in {
      from {
        opacity: 0;
        transform: translateY(10px) scale(0.98);
      }
      to {
        opacity: 1;
        transform: translateY(0) scale(1);
      }
    }
    :host { display: contents; }
    dialog {
      width: min(620px, calc(100vw - 32px));
      padding: 0;
      overflow: hidden;
      border: 1px solid var(--border-strong);
      border-radius: var(--r-dialog);
      background: var(--bg-1);
      color: var(--text-1);
      box-shadow: var(--shadow-dialog);
    }
    dialog[open] { animation: palette-in var(--dur-normal) var(--ease-spring) both; }
    dialog::backdrop { background: rgb(2 4 10 / 55%); backdrop-filter: blur(2px); }
    .search {
      display: flex;
      align-items: center;
      gap: var(--sp-2);
      padding: var(--sp-4);
      border-bottom: 1px solid var(--border);
      background: var(--bg-2);
    }
    .search-icon { color: var(--accent); font: 700 18px var(--font-mono); }
    input {
      min-width: 0;
      flex: 1;
      border: 0;
      outline: 0;
      background: transparent;
      color: var(--text-1);
      font: 500 14px var(--font-ui);
    }
    .esc { color: var(--text-3); font: var(--fs-xs) var(--font-mono); }
    .list { padding: var(--sp-2); max-height: 360px; overflow-y: auto; }
    button {
      display: grid;
      grid-template-columns: 1fr auto;
      gap: var(--sp-3);
      width: 100%;
      min-height: 44px;
      padding: 8px var(--sp-3);
      border: 1px solid transparent;
      border-radius: var(--r-control);
      background: transparent;
      color: var(--text-1);
      text-align: left;
      cursor: pointer;
    }
    button {
      transition:
        background var(--dur-fast) var(--ease-out),
        border-color var(--dur-fast) var(--ease-out),
        transform var(--dur-fast) var(--ease-out);
    }
    button:hover, button:focus-visible, button.selected {
      transform: translateX(2px);
      border-color: var(--accent-dim);
      background: var(--bg-2);
      outline: none;
    }
    button.selected {
      box-shadow: inset 3px 0 0 var(--accent);
      background: var(--active-bg);
    }
    .label { font-weight: 600; }
    .hint { color: var(--text-3); font: var(--fs-xs) var(--font-mono); }
    .empty { padding: var(--sp-6); color: var(--text-2); text-align: center; }
    footer {
      display: flex;
      gap: var(--sp-3);
      padding: var(--sp-2) var(--sp-3);
      border-top: 1px solid var(--border);
      color: var(--text-3);
      font-size: var(--fs-xs);
    }
    kbd {
      padding: 1px 5px;
      border: 1px solid var(--border);
      border-radius: 3px;
      background: var(--bg-2);
      font: var(--fs-xs) var(--font-mono);
    }
  `;

  override connectedCallback(): void {
    super.connectedCallback();
    this.unsubscribes.push(
      workspaceStore.subscribe((state) => {
        this.workspaceState = state;
        const count = this.filteredCommands().length;
        if (this.selectedIndex >= count) this.selectedIndex = Math.max(0, count - 1);
        this.syncDialog();
      }),
      projectStore.subscribe((state) => {
        this.projectOpen = state.project !== null;
      }),
    );
    window.addEventListener("keydown", this.onKeyDown);
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    for (const unsubscribe of this.unsubscribes) unsubscribe();
    this.unsubscribes = [];
    window.removeEventListener("keydown", this.onKeyDown);
  }

  private commands(): PaletteCommand[] {
    return [
      { id: "overview", label: "Open project live home", hint: "Home", view: "overview", run: () => workspaceStore.openView("overview") },
      { id: "assembly", label: "Open assembly view", hint: "Ctrl+1", view: "assembly", run: () => workspaceStore.openView("assembly") },
      { id: "pseudocode", label: "Open pseudocode view", hint: "Ctrl+2", view: "pseudocode", run: () => workspaceStore.openView("pseudocode") },
      { id: "hex", label: "Open hex view", hint: "Ctrl+3", view: "hex", run: () => workspaceStore.openView("hex") },
      { id: "graph", label: "Open graph view", hint: "Ctrl+4", view: "graph", run: () => workspaceStore.openView("graph") },
      { id: "ai", label: "Open AI investigator", hint: "Evidence", view: "ai", run: () => workspaceStore.openView("ai") },
      { id: "ai-tab", label: "Open AI and MCP panel tab", hint: "Ctrl+Alt+A", run: () => workspaceStore.setRightTab("ai") },
      { id: "live-tab", label: "Open Live Code panel tab", hint: "Ctrl+Alt+L", run: () => workspaceStore.setRightTab("live") },
      { id: "inspector-tab", label: "Open inspector panel tab", hint: "Ctrl+Alt+I", run: () => workspaceStore.setRightTab("inspector") },
      { id: "reset-sizes", label: "Reset panel sizes", hint: "Layout", run: () => { workspaceStore.setPanelWidths(288, 340); workspaceStore.setBottomHeight(200); } },
      { id: "mcp", label: "Open MCP monitor", hint: "Protocol", view: "mcp", run: () => workspaceStore.openView("mcp") },
      { id: "plugins", label: "Open plugin manager", hint: "Trust", view: "plugins", run: () => workspaceStore.openView("plugins") },
      { id: "health", label: "Open engineering health", hint: "Perf + security", view: "health", run: () => workspaceStore.openView("health") },
      { id: "release", label: "Open release center", hint: "Signed gates", view: "release", run: () => workspaceStore.openView("release") },
      { id: "onboarding", label: "Open launch page", hint: "Setup", view: "onboarding", run: () => workspaceStore.openView("onboarding") },
      { id: "evidence", label: "Open evidence cabinet", hint: "Cases", view: "evidence", run: () => workspaceStore.openView("evidence") },
      { id: "settings", label: "Open settings", hint: "Preferences", view: "settings", run: () => workspaceStore.openView("settings") },
      { id: "debugger", label: "Open debugger centre", hint: "Consent", view: "debugger", run: () => workspaceStore.openView("debugger") },
      { id: "diff", label: "Open binary diff", hint: "Structural", view: "diff", run: () => workspaceStore.openView("diff") },
      { id: "intelligence", label: "Open indicators and signatures", hint: "Evidence", view: "intelligence", run: () => workspaceStore.openView("intelligence") },
      { id: "console", label: "Toggle analysis console", hint: "Ctrl+J", run: () => workspaceStore.setConsoleOpen(!this.workspaceState.consoleOpen) },
      { id: "explorer", label: "Toggle explorer", hint: "Ctrl+B", run: () => workspaceStore.setExplorerOpen(!this.workspaceState.explorerOpen) },
      { id: "inspector", label: "Toggle inspector", hint: "Ctrl+Alt+B", run: () => workspaceStore.setInspectorOpen(!this.workspaceState.inspectorOpen) },
      { id: "theme", label: "Toggle colour theme", hint: "Theme", run: () => uiStore.setTheme(uiStore.getState().theme === "dark" ? "light" : "dark") },
      ...(!this.projectOpen ? [{ id: "open", label: "Open a project", hint: "Ctrl+Shift+O", run: () => this.dispatchFocus("open") }] : []),
    ];
  }

  private filteredCommands(): PaletteCommand[] {
    const query = this.workspaceState.commandQuery.trim().toLowerCase();
    return this.commands().filter((command) =>
      query === "" || `${command.label} ${command.hint}`.toLowerCase().includes(query),
    );
  }

  private syncDialog(): void {
    const dialog = this.renderRoot.querySelector<HTMLDialogElement>("dialog");
    if (dialog === null) return;
    if (this.workspaceState.commandPaletteOpen && !dialog.open) {
      dialog.showModal();
      queueMicrotask(() => this.renderRoot.querySelector<HTMLInputElement>("input")?.focus());
    } else if (!this.workspaceState.commandPaletteOpen && dialog.open) {
      dialog.close();
    }
  }

  private dispatchFocus(mode: "open"): void {
    this.dispatchEvent(new CustomEvent("ravel:focus-project-form", {
      bubbles: true,
      composed: true,
      detail: { mode },
    }));
  }

  private run(command: PaletteCommand): void {
    command.run();
    workspaceStore.setCommandPaletteOpen(false);
    uiStore.log("workspace.command", "ok", command.label);
  }

  private onKeyDown = (event: KeyboardEvent): void => {
    const mod = event.ctrlKey || event.metaKey;
    if (mod && event.key.toLowerCase() === "k") {
      event.preventDefault();
      workspaceStore.setCommandPaletteOpen(!this.workspaceState.commandPaletteOpen);
    }
    if (this.workspaceState.commandPaletteOpen && event.key === "Escape") {
      workspaceStore.setCommandPaletteOpen(false);
      return;
    }
    if (this.workspaceState.commandPaletteOpen) {
      const commands = this.filteredCommands();
      if (event.key === "ArrowDown" && commands.length > 0) {
        event.preventDefault();
        this.selectedIndex = (this.selectedIndex + 1) % commands.length;
        this.requestUpdate();
      } else if (event.key === "ArrowUp" && commands.length > 0) {
        event.preventDefault();
        this.selectedIndex = (this.selectedIndex - 1 + commands.length) % commands.length;
        this.requestUpdate();
      } else if (event.key === "Enter" && commands[this.selectedIndex] !== undefined) {
        event.preventDefault();
        this.run(commands[this.selectedIndex]!);
      }
    }
  };

  override render(): TemplateResult {
    const commands = this.filteredCommands();
    return html`
      <dialog aria-label="Command palette" @close=${() => workspaceStore.setCommandPaletteOpen(false)}>
        <div class="search">
          <span class="search-icon" aria-hidden="true">⌕</span>
          <input
            aria-label="Search commands"
            placeholder="Search commands…"
            .value=${this.workspaceState.commandQuery}
            @input=${(event: Event) => {
              this.selectedIndex = 0;
              workspaceStore.setCommandQuery((event.target as HTMLInputElement).value);
            }}
          />
          <span class="esc">Esc</span>
        </div>
        <div class="list" role="listbox" aria-label="Commands">
          ${commands.length === 0
            ? html`<div class="empty">No matching command.</div>`
            : commands.map((command) => html`
                <button
                  type="button"
                  role="option"
                  aria-selected=${commands.indexOf(command) === this.selectedIndex ? "true" : "false"}
                  class=${commands.indexOf(command) === this.selectedIndex ? "selected" : ""}
                  @click=${() => this.run(command)}
                >
                  <span class="label">${command.label}</span>
                  <span class="hint">${command.hint}</span>
                </button>
              `)}
        </div>
        <footer><span><kbd>↑</kbd> <kbd>↓</kbd> navigate</span><span><kbd>Enter</kbd> run</span><span><kbd>Esc</kbd> close</span></footer>
      </dialog>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-command-palette": RavelCommandPalette;
  }
}
