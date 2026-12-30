/**
 * Small CodeMirror 6 host used by the bounded assembly viewer.
 *
 * The editor is read-only: navigation is interactive, but mutations remain
 * behind explicit Rust commands. Each line retains its real RVA as metadata
 * so selection can synchronize with the inspector and graph.
 */

import { EditorState, StateEffect, StateField } from "@codemirror/state";
import {
  Decoration,
  EditorView,
  keymap,
  type DecorationSet,
} from "@codemirror/view";
import { LitElement, css, html, type TemplateResult } from "lit";
import { customElement, property } from "lit/decorators.js";

export interface CodeEditorLine {
  rva: string;
  text: string;
  bookmarked: boolean;
}

const setLineDecorations = StateEffect.define<DecorationSet>();

const lineDecorations = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(value, transaction) {
    for (const effect of transaction.effects) {
      if (effect.is(setLineDecorations)) return effect.value;
    }
    return value;
  },
  provide: (field) => EditorView.decorations.from(field),
});

const editorTheme = EditorView.theme({
  "&": {
    height: "100%",
    backgroundColor: "transparent",
    color: "var(--ed-instr)",
  },
  ".cm-scroller": {
    overflow: "auto",
    fontFamily: "var(--font-mono)",
    fontSize: "12px",
    lineHeight: "1.7",
  },
  ".cm-content": {
    padding: "var(--sp-2) 0",
    caretColor: "transparent",
  },
  ".cm-line": {
    padding: "2px var(--sp-3)",
    cursor: "pointer",
    borderBottom: "1px solid rgb(255 255 255 / 3%)",
  },
  ".cm-line:hover": {
    backgroundColor: "var(--accent-wash)",
  },
  ".cm-ravel-selected": {
    backgroundColor: "var(--accent-wash)",
    boxShadow: "inset 2px 0 var(--accent)",
  },
  ".cm-ravel-bookmarked": {
    color: "var(--accent-strong)",
  },
  ".cm-gutters": {
    display: "none",
  },
});

@customElement("ravel-code-editor")
export class RavelCodeEditor extends LitElement {
  @property({ attribute: false }) lines: readonly CodeEditorLine[] = [];
  @property({ attribute: false }) selectedRva: string | null = null;

  private view: EditorView | null = null;

  static override styles = css`
    :host {
      display: block;
      min-height: 0;
      height: 100%;
      background: var(--bg-0);
    }
    .editor {
      height: 100%;
      min-height: 120px;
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

  override render(): TemplateResult {
    return html`<div class="editor" aria-label="Read-only assembly editor"></div>`;
  }

  override firstUpdated(): void {
    const parent = this.renderRoot.querySelector<HTMLDivElement>(".editor");
    if (parent === null) return;
    const state = EditorState.create({
      doc: this.text(),
      extensions: [
        EditorState.readOnly.of(true),
        EditorView.editable.of(false),
        EditorView.lineWrapping,
        lineDecorations,
        editorTheme,
        keymap.of([]),
        EditorView.domEventHandlers({
          click: (event, view) => {
            const position = view.posAtCoords({
              x: event.clientX,
              y: event.clientY,
            });
            if (position === null) return false;
            const lineIndex = view.state.doc.lineAt(position).number - 1;
            const line = this.lines[lineIndex];
            if (line !== undefined) {
              this.dispatchEvent(new CustomEvent("ravel:code-select", {
                bubbles: true,
                composed: true,
                detail: { rva: line.rva },
              }));
            }
            return false;
          },
        }),
      ],
    });
    this.view = new EditorView({ state, parent });
    this.applyDecorations();
  }

  override updated(changed: Map<string, unknown>): void {
    if (
      this.view !== null &&
      (changed.has("lines") || changed.has("selectedRva"))
    ) {
      const nextText = this.text();
      if (this.view.state.doc.toString() !== nextText) {
        this.view.dispatch({
          changes: { from: 0, to: this.view.state.doc.length, insert: nextText },
        });
      }
      this.applyDecorations();
    }
  }

  override disconnectedCallback(): void {
    this.view?.destroy();
    this.view = null;
    super.disconnectedCallback();
  }

  private text(): string {
    return this.lines.map((line) => line.text).join("\n");
  }

  private applyDecorations(): void {
    if (this.view === null) return;
    const decorations = [];
    for (let index = 0; index < this.lines.length; index += 1) {
      const line = this.lines[index];
      if (line === undefined) continue;
      const documentLine = this.view.state.doc.line(index + 1);
      const classes = [
        line.rva === this.selectedRva ? "cm-ravel-selected" : "",
        line.bookmarked ? "cm-ravel-bookmarked" : "",
      ].filter((value) => value !== "").join(" ");
      if (classes !== "") {
        decorations.push(
          Decoration.line({ attributes: { class: classes } }).range(documentLine.from),
        );
      }
    }
    this.view.dispatch({
      effects: setLineDecorations.of(Decoration.set(decorations)),
    });
  }
}

declare global {
  interface HTMLElementTagNameMap {
    "ravel-code-editor": RavelCodeEditor;
  }
}
