import type { Controller } from "./controller";
import type { Action, Telemetry } from "./gen/protocol";

export function el<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}, ...children: (Node | string)[]): HTMLElementTagNameMap[K] {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
}

export function sheet(css: string): CSSStyleSheet {
  const s = new CSSStyleSheet();
  s.replaceSync(css);
  return s;
}

export const icon = (path: string) => `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${path}"/></svg>`;

export const theme = sheet(`
:host {
  --fg: var(--v1z-fg, #eef1f7);
  --dim: var(--v1z-dim, #9aa3b8);
  --line: var(--v1z-line, rgb(255 255 255 / 0.12));
  --glass: var(--v1z-glass, rgb(12 14 21 / 0.72));
  --accent: var(--v1z-accent, #3de0ff);
  --warn: var(--v1z-warn, #ffcc66);
  --error: var(--v1z-error, #ff6b7a);
  --mono: var(--v1z-mono, ui-monospace, "SF Mono", "DejaVu Sans Mono", monospace);
  display: block;
  min-width: 0;
  color: var(--fg);
  font-family: var(--v1z-font, inherit);
  -webkit-tap-highlight-color: transparent;
}
:host([hidden]) { display: none; }
* { box-sizing: border-box; }
[hidden] { display: none !important; }
button, select {
  font: inherit; color: inherit; flex: none; height: 2em; padding: 0 0.75em; line-height: 1;
  border: 1px solid var(--line); border-radius: 6px; background: rgb(255 255 255 / 0.07); cursor: pointer;
}
select { appearance: none; -webkit-appearance: none; min-width: 5.5em; }
button[aria-pressed="true"] { background: rgb(61 224 255 / 0.18); border-color: var(--accent); }
button:active { transform: translateY(1px); }
.row { display: flex; align-items: center; gap: 0.5em; min-width: 0; }
.name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.tag { color: var(--dim); font-size: 0.85em; white-space: nowrap; }
`);

export abstract class Bound extends HTMLElement {
  protected ctl?: Controller;
  protected root: ShadowRoot;
  private offs: (() => void)[] = [];
  private pending?: Telemetry;
  private raf = 0;

  constructor(css: CSSStyleSheet, ...children: Node[]) {
    super();
    this.root = this.attachShadow({ mode: "open" });
    this.root.adoptedStyleSheets = [theme, css];
    this.root.append(...children);
  }

  set controller(c: Controller | undefined) {
    for (const off of this.offs) off();
    this.ctl = c;
    this.offs = c ? [c.subscribe(() => this.paint()), ...(c.telemetry ? [c.telemetry((t) => this.queue(t))] : [])] : [];
    for (const child of this.root.querySelectorAll<Bound>("[data-bound]")) child.controller = c;
    this.paint();
  }

  get controller() {
    return this.ctl;
  }

  connectedCallback() {
    this.paint();
  }

  protected abstract paint(): void;

  protected frame(_t: Telemetry) {}

  private queue(t: Telemetry) {
    this.pending = t;
    if (this.raf) return;
    this.raf = requestAnimationFrame(() => {
      this.raf = 0;
      if (this.pending && this.isConnected) this.frame(this.pending);
    });
  }

  protected send(action: Action) {
    this.ctl?.send(action);
  }
}

export function child<T extends Bound>(tag: string, props: Record<string, string> = {}): T {
  const e = document.createElement(tag) as T;
  e.dataset.bound = "";
  for (const [k, v] of Object.entries(props)) e.setAttribute(k, v);
  return e;
}
