/**
 * Bounded CFG view (TASK-07.04).
 *
 * This is intentionally dependency-free until the Sigma/Canvas spike is
 * ratified. Nodes and edges are derived only from the real disassembly DTO;
 * large graphs are decimated to a navigable summary and say so explicitly.
 */

import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, state } from "lit/decorators.js";
import { ipc } from "../services/ipc-client.js";
import type { CallGraphDto } from "../contracts/dto.js";
import { projectStore, type ProjectState } from "../stores/project-store.js";
import { uiStore } from "../stores/ui-store.js";
import { workspaceStore, type WorkspaceState } from "../stores/workspace-store.js";

const MAX_RENDERED_BLOCKS = 120;
const NODE_W = 156;
const NODE_H = 48;
const COLS = 4;
const GAP_X = 42;
const GAP_Y = 56;

interface GraphNode {
  id: string;
  label: string;
  instructionCount: number;
  x: number;
  y: number;
}

interface GraphEdge {
  from: string;
  to: string;
}

@customElement("ravel-graph-view")
export class RavelGraphView extends LitElement {
  @state() private projectState: ProjectState = projectStore.getState();
  @state() private workspaceState: WorkspaceState = workspaceStore.getState();
  @state() private query = "";
  @state() private zoom = 1;
  @state() private graphMode: "cfg" | "call" = "cfg";
  @state() private callGraph: CallGraphDto | null = null;
  @state() private callLoading = false;
  private callKey = "";
  private unsubscribes: Array<() => void> = [];

  static override styles = css`
    :host {
      display: flex;
      flex-direction: column;
      min-width: 0;
      min-height: 0;
      height: 100%;
      background: var(--bg-0);
      color: var(--text-1);
    }
    .toolbar {
      display: flex;
      align-items: center;
      gap: var(--sp-3);
      min-height: 42px;
      padding: 0 var(--sp-3);
      border-bottom: 1px solid var(--border);
      background: var(--bg-1);
    }
    .title { font-weight: 650; }
    .meta { color: var(--text-3); font: var(--fs-xs) var(--font-mono); }
    .spacer { flex: 1; }
    .badge {
      padding: 3px 8px;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      color: var(--text-2);
      font-size: var(--fs-xs);
    }
    .badge.decimated { border-color: var(--warn); color: var(--warn); }
    .surface { flex: 1; min-height: 0; overflow: auto; }
    .canvas {
      position: relative;
      min-width: 760px;
      min-height: 420px;
      padding: var(--sp-6);
    }
    svg {
      display: block;
      width: 100%;
      min-width: 720px;
      height: auto;
      overflow: visible;
    }
    .edge {
      fill: none;
      stroke: var(--border-strong);
      stroke-width: 1.5;
      marker-end: url(#arrow);
    }
    .edge.selected { stroke: var(--accent); }
    .node {
      fill: var(--bg-1);
      stroke: var(--border-strong);
      stroke-width: 1;
      cursor: pointer;
    }
    .node:hover, .node:focus { stroke: var(--accent); }
    .node.selected { fill: var(--accent-wash); stroke: var(--accent); stroke-width: 1.5; }
    .node-label {
      fill: var(--text-1);
      font: 600 11px var(--font-mono);
      pointer-events: none;
    }
    .node-count {
      fill: var(--text-3);
      font: 10px var(--font-ui);
      pointer-events: none;
    }
    .notice {
      margin: var(--sp-3);
      padding: var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-panel);
      color: var(--text-2);
    }
    .notice strong { display: block; margin-bottom: var(--sp-2); color: var(--text-1); }
    .notice p { line-height: 1.6; }
    button {
      min-height: 32px;
      padding: 0 var(--sp-3);
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-2);
      color: var(--text-1);
      cursor: pointer;
    }
    button:hover { border-color: var(--accent); background: var(--accent-wash); }
    button:focus-visible { outline: var(--focus-ring); outline-offset: var(--focus-offset); }
    button:disabled { cursor: not-allowed; opacity: .55; }
    .search {
      display: flex;
      align-items: center;
      gap: var(--sp-2);
    }
    .search input {
      min-height: var(--control-h);
      min-width: 150px;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      background: var(--bg-0);
      color: var(--text-1);
      padding: 0 var(--sp-2);
      font: var(--fs-sm) var(--font-mono);
    }
    .search input:focus-visible { outline: var(--focus-ring); outline-offset: 2px; }
    .dim { opacity: .32; }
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

    .mode-group {
      display: inline-flex;
      border: 1px solid var(--border);
      border-radius: var(--r-control);
      overflow: hidden;
    }
    .mode-group button {
      border: 0;
      border-right: 1px solid var(--border);
      border-radius: 0;
      min-height: 28px;
    }
    .mode-group button:last-child {
      border-right: 0;
    }
    .mode-group button[aria-pressed="true"] {
      background: var(--active-bg);
      color: var(--accent-strong);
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
      projectStore.subscribe((state) => {
        this.projectState = state;
        void this.maybeLoadCallGraph();
      }),
      workspaceStore.subscribe((state) => { this.workspaceState = state; }),
    );
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    for (const unsubscribe of this.unsubscribes) unsubscribe();
    this.unsubscribes = [];
  }

  private setGraphMode(mode: "cfg" | "call"): void {
    this.graphMode = mode;
    if (mode === "call") {
      void this.maybeLoadCallGraph();
    }
  }

  private async maybeLoadCallGraph(): Promise<void> {
    if (this.graphMode !== "call") return;
    const imageId = this.projectState.selectedImageId;
    if (imageId === null) {
      this.callGraph = null;
      this.callKey = "";
      return;
    }
    if (imageId === this.callKey || this.callLoading) return;
    this.callKey = imageId;
    this.callLoading = true;
    try {
      this.callGraph = await ipc.imageCallGraph(imageId);
    } catch {
      this.callGraph = null;
    } finally {
      this.callLoading = false;
    }
  }

  private renderCallGraph(): TemplateResult {
    const cg = this.callGraph;
    if (this.callLoading) {
      return html`<section class="notice" role="status">
        <strong>Loading call graph</strong>
        <p>Reading stored functions and direct call cross-references.</p>
      </section>`;
    }
    if (cg === null || cg.nodes.length === 0) {
      return html`
        <section class="notice" role="status">
          <strong>Call graph is empty</strong>
          <p>Run recursive analysis in Assembly first. The call graph is built from stored function candidates and direct call or jump cross-references.</p>
          <button type="button" @click=${() => workspaceStore.openView("assembly")}>Open assembly</button>
        </section>
      `;
    }
    const levels = new Map<number, CallGraphDto["nodes"]>();
    for (const node of cg.nodes) {
      const level = node.level ?? -1;
      const bucket = levels.get(level) ?? [];
      bucket.push(node);
      levels.set(level, bucket);
    }
    const cols = [...levels.keys()].sort((a, b) => a - b);
    const pos = new Map<string, { x: number; y: number }>();
    let maxRows = 1;
    cols.forEach((level, col) => {
      const bucket = levels.get(level) ?? [];
      maxRows = Math.max(maxRows, bucket.length);
      bucket.forEach((node, row) => {
        pos.set(node.entry_rva, { x: 100 + col * 200, y: 46 + row * 64 });
      });
    });
    const width = cols.length * 200 + 60;
    const height = maxRows * 64 + 46;
    const selected = this.workspaceState.selectedRva;
    return html`
      <div class="canvas">
        <svg
          viewBox=${`0 0 ${width} ${height}`}
          width=${width * this.zoom}
          height=${height * this.zoom}
          role="img"
          aria-label="Call graph"
        >
          <defs>
            <marker id="arrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto">
              <path d="M0,0 L8,4 L0,8 Z" fill="var(--border-strong)"></path>
            </marker>
          </defs>
          ${cg.edges.map((edge) => {
            const a = pos.get(edge.from_rva);
            const b = pos.get(edge.to_rva);
            if (a === undefined || b === undefined) return "";
            return html`<path class="edge" d=${`M ${a.x} ${a.y} C ${a.x + 40} ${a.y}, ${b.x - 40} ${b.y}, ${b.x} ${b.y}`}></path>`;
          })}
          ${cg.nodes.map((node) => {
            const point = pos.get(node.entry_rva);
            if (point === undefined) return "";
            const label = node.name ?? node.entry_rva;
            const short = label.length > 18 ? `${label.slice(0, 17)}...` : label;
            return html`
              <g
                tabindex="0"
                role="button"
                aria-label=${`Function ${label} at ${node.entry_rva}`}
                @click=${() => workspaceStore.selectAddress(node.entry_rva)}
                @keydown=${(event: KeyboardEvent) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    workspaceStore.selectAddress(node.entry_rva);
                  }
                }}
              >
                <rect class="node ${selected === node.entry_rva ? "selected" : ""}" x=${point.x - 70} y=${point.y - 20} width=${140} height=${40} rx="8"></rect>
                <text class="node-label" x=${point.x} y=${point.y - 1} text-anchor="middle">${short}</text>
                <text class="node-count" x=${point.x} y=${point.y + 13} text-anchor="middle">${node.entry_rva}${node.level === null ? " unreachable" : ` L${node.level}`}</text>
              </g>
            `;
          })}
        </svg>
        <p class="meta" style="margin-top:var(--sp-3)">
          ${cg.nodes.length} functions · ${cg.edges.length} edges · ${cg.unresolved_indirect_count} unresolved indirect${cg.truncated ? " · truncated" : ""}
        </p>
      </div>
    `;
  }

  private graph(): { nodes: GraphNode[]; edges: GraphEdge[]; decimated: boolean } | null {
    const disassembly = this.projectState.disassembly;
    if (disassembly === null || disassembly.blocks.length === 0) return null;

    const blocks = disassembly.blocks.slice(0, MAX_RENDERED_BLOCKS);
    const instructionCounts = new Map<string, number>();
    for (const instruction of disassembly.instructions) {
      for (const block of blocks) {
        if (instruction.rva >= block.start_rva && instruction.rva <= block.end_rva) {
          instructionCounts.set(block.start_rva, (instructionCounts.get(block.start_rva) ?? 0) + 1);
          break;
        }
      }
    }
    const nodes = blocks.map((block, index) => ({
      id: block.start_rva,
      label: `${block.start_rva} to ${block.end_rva}`,
      instructionCount: instructionCounts.get(block.start_rva) ?? 0,
      x: (index % COLS) * (NODE_W + GAP_X),
      y: Math.floor(index / COLS) * (NODE_H + GAP_Y),
    }));
    const nodeIds = new Set(nodes.map((node) => node.id));
    const edges: GraphEdge[] = [];
    for (const block of blocks) {
      for (const successor of block.successors) {
        if (nodeIds.has(successor)) edges.push({ from: block.start_rva, to: successor });
      }
    }
    return { nodes, edges, decimated: disassembly.blocks_truncated || disassembly.blocks.length > MAX_RENDERED_BLOCKS };
  }

  private nodePosition(node: GraphNode): [number, number] {
    return [node.x + NODE_W / 2, node.y + NODE_H / 2];
  }

  private selectNode(node: GraphNode): void {
    workspaceStore.selectAddress(node.id, node.id);
    uiStore.log("workspace.graph.select", "info", `CFG block ${node.id}`);
  }

  private nodeMatches(node: GraphNode): boolean {
    const needle = this.query.trim().toLowerCase();
    return needle === "" || node.id.toLowerCase().includes(needle) || node.label.toLowerCase().includes(needle);
  }

  private findFirstMatch(): void {
    const graph = this.graph();
    if (graph === null) return;
    const hit = graph.nodes.find((node) => this.nodeMatches(node));
    if (hit !== undefined) {
      this.selectNode(hit);
    } else {
      uiStore.log("workspace.graph.search", "info", `no block matches "${this.query.trim()}"`);
    }
  }

  private stepZoom(delta: number): void {
    this.zoom = Math.min(2, Math.max(0.5, Math.round((this.zoom + delta) * 100) / 100));
  }

  override render(): TemplateResult {
    const graph = this.graph();
    const image = this.projectState.imageDetail?.image;
    const width = COLS * NODE_W + (COLS - 1) * GAP_X;
    const rows = graph === null ? 1 : Math.max(1, Math.ceil(graph.nodes.length / COLS));
    const height = rows * NODE_H + (rows - 1) * GAP_Y;
    return html`
      <div class="toolbar">
        <span class="title">${this.graphMode === "call" ? "Call graph" : "Control-flow graph"}</span>
        <div class="mode-group" role="group" aria-label="Graph mode">
          <button
            type="button"
            aria-pressed=${this.graphMode === "cfg" ? "true" : "false"}
            @click=${() => this.setGraphMode("cfg")}
          >
            CFG
          </button>
          <button
            type="button"
            aria-pressed=${this.graphMode === "call" ? "true" : "false"}
            @click=${() => this.setGraphMode("call")}
          >
            Call graph
          </button>
        </div>
        <span class="meta">${image?.arch ?? "no image"}</span>
        <form
          class="search"
          @submit=${(event: Event) => {
            event.preventDefault();
            this.findFirstMatch();
          }}
        >
          <input
            type="search"
            aria-label="Find block by RVA"
            placeholder="find block RVA…"
            .value=${this.query}
            @input=${(event: Event) => {
              this.query = (event.target as HTMLInputElement).value;
            }}
          />
          <button type="submit" ?disabled=${graph === null || this.query.trim() === ""}>
            Find block
          </button>
        </form>
        ${graph !== null && this.query.trim() !== ""
          ? html`<span class="meta" role="status">${graph.nodes.filter((node) => this.nodeMatches(node)).length} matches</span>`
          : ""}
        <span class="spacer"></span>
        <button
          type="button"
          aria-label="Zoom graph out"
          ?disabled=${this.zoom <= 0.5}
          @click=${() => this.stepZoom(-0.25)}
        >
          −
        </button>
        <span class="meta">${Math.round(this.zoom * 100)}%</span>
        <button
          type="button"
          aria-label="Zoom graph in"
          ?disabled=${this.zoom >= 2}
          @click=${() => this.stepZoom(0.25)}
        >
          +
        </button>
        ${this.graphMode === "call"
          ? html`<span class="badge">${this.callGraph === null ? "call graph" : `${this.callGraph.nodes.length} functions`}</span>`
          : graph === null
            ? html`<span class="badge">empty</span>`
          : html`<span class="badge ${graph.decimated ? "decimated" : ""}">
              ${graph.nodes.length} nodes${graph.decimated ? " · decimated" : ""}
            </span>`}
      </div>
      <div class="surface">
        ${this.graphMode === "call"
          ? this.renderCallGraph()
          : graph === null
          ? html`
              <section class="notice" role="status">
                <strong>CFG is empty</strong>
                <p>Run recursive or linear disassembly first. The graph will use the returned basic blocks and preserve unresolved indirect edges as analysis metadata.</p>
                <button type="button" @click=${() => workspaceStore.openView("assembly")}>Open assembly</button>
              </section>
            `
          : html`
              ${graph.decimated
                ? html`<section class="notice" style="margin:var(--sp-4) var(--sp-6);padding:var(--sp-3)">
                    <strong>Large graph summary</strong>
                    <p style="margin:0">Showing the first ${MAX_RENDERED_BLOCKS} blocks to protect the DOM and canvas budget. The backend reports ${this.projectState.disassembly?.block_total ?? graph.nodes.length} total blocks.</p>
                  </section>`
                : ""}
              <div class="canvas">
                <svg
                  viewBox=${`0 0 ${width + 24} ${height + 24}`}
                  width=${(width + 24) * this.zoom}
                  height=${(height + 24) * this.zoom}
                  role="img"
                  aria-label="Control-flow graph"
                >
                  <defs>
                    <marker id="arrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto">
                      <path d="M0,0 L8,4 L0,8 Z" fill="var(--border-strong)"></path>
                    </marker>
                  </defs>
                  ${graph.edges.map((edge) => {
                    const from = graph.nodes.find((node) => node.id === edge.from);
                    const to = graph.nodes.find((node) => node.id === edge.to);
                    if (from === undefined || to === undefined) return "";
                    const [x1, y1] = this.nodePosition(from);
                    const [x2, y2] = this.nodePosition(to);
                    const selected = this.workspaceState.selectedBlock === edge.from;
                    const dimmed = !this.nodeMatches(from) || !this.nodeMatches(to);
                    return html`<path class="edge ${selected ? "selected" : ""} ${dimmed ? "dim" : ""}" d=${`M ${x1} ${y1} C ${x1} ${y1 + 28}, ${x2} ${y2 - 28}, ${x2} ${y2}`}></path>`;
                  })}
                  ${graph.nodes.map((node) => {
                    const selected = this.workspaceState.selectedBlock === node.id;
                    return html`
                      <g
                        class=${this.nodeMatches(node) ? "" : "dim"}
                        tabindex="0"
                        role="button"
                        aria-label=${`Basic block ${node.label}, ${node.instructionCount} instructions`}
                        @click=${() => this.selectNode(node)}
                        @keydown=${(event: KeyboardEvent) => {
                          if (event.key === "Enter" || event.key === " ") {
                            event.preventDefault();
                            this.selectNode(node);
                          }
                        }}
                      >
                        <rect class="node ${selected ? "selected" : ""}" x=${node.x} y=${node.y} width=${NODE_W} height=${NODE_H} rx="6"></rect>
                        <text class="node-label" x=${node.x + 10} y=${node.y + 20}>${node.label}</text>
                        <text class="node-count" x=${node.x + 10} y=${node.y + 36}>${node.instructionCount} instructions</text>
                      </g>
                    `;
                  })}
                </svg>
              </div>
            `}
      </div>
    `;
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-graph-view": RavelGraphView;
  }
}
