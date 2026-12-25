import { Bound, el, sheet } from "./dom";
import type { LogLine } from "./gen/protocol";

export function clock(seconds: number) {
  const m = Math.floor(seconds / 60);
  return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;
}

const css = sheet(`
:host { display: flex; flex-direction: column; min-height: 0; }
.box { display: flex; flex-direction: column; gap: 0.3em; min-height: 0; flex: 1; }
header { display: flex; align-items: center; gap: 0.6em; color: var(--dim); cursor: pointer; }
.count { font-size: 0.85em; }
header button { margin-left: auto; height: 1.8em; font-size: 0.9em; }
.logs {
  flex: 1; min-height: 0; overflow-y: auto; padding: 0.4em 0.6em;
  border: 1px solid var(--line); border-radius: 6px; background: rgb(0 0 0 / 0.35);
  font: 0.86em/1.35 var(--mono);
}
:host(:not([open])) .logs { flex: none; height: calc(5 * 1.35em + 2px); padding-top: 0; padding-bottom: 0; }
:host(:not([open])) .text { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
.line { display: flex; gap: 0.6em; }
time { color: var(--dim); flex: none; }
time.short { display: none; }
.src { color: var(--accent); flex: none; min-width: 4.8em; }
.text { white-space: pre-wrap; word-break: break-word; }
.warn .text { color: var(--warn); }
.error .text { color: var(--error); }
:host([touch]) header button { height: 44px; min-width: 44px; }
:host([touch][open]) .logs { flex: none; height: 60vh; }
@media (max-width: 480px) {
  :host(:not([open])) time:not(.short) { display: none; }
  :host(:not([open])) time.short { display: inline; }
  .src { min-width: 0; }
}
`);

export class Logs extends Bound {
  static observedAttributes = ["open"];

  private count = el("span", { className: "count" });
  private toggle = el("button", { type: "button" });
  private box = el("div", { className: "logs" });
  private shown?: readonly LogLine[];
  private stick = true;

  constructor() {
    super(css);
    const header = el("header", {}, el("span", { textContent: "Log" }), this.count, this.toggle);
    this.root.append(el("section", { className: "box" }, header, this.box));
    header.addEventListener("click", () => {
      this.toggleAttribute("open");
      const key = this.storageKey;
      if (key)
        try {
          localStorage.setItem(key, this.hasAttribute("open") ? "1" : "0");
        } catch {}
    });
    this.box.addEventListener("scroll", () => (this.stick = this.box.scrollTop + this.box.clientHeight >= this.box.scrollHeight - 8));
  }

  private get storageKey() {
    const name = this.getAttribute("remember");
    return name ? `logs-open-${name}` : "";
  }

  connectedCallback() {
    const key = this.storageKey;
    if (key)
      try {
        this.toggleAttribute("open", localStorage.getItem(key) === "1");
      } catch {}
    super.connectedCallback();
  }

  attributeChangedCallback() {
    this.toggle.textContent = this.hasAttribute("open") ? "Collapse" : "Expand";
    this.stick = true;
    this.follow();
  }

  protected paint() {
    const logs = this.ctl?.logs ?? [];
    this.hidden = !this.ctl?.logs;
    this.count.textContent = String(logs.length);
    this.toggle.textContent = this.hasAttribute("open") ? "Collapse" : "Expand";
    if (logs === this.shown) return;
    const prev = this.shown ?? [];
    const dropped = logs.length ? prev.indexOf(logs[0]) : -1;
    if (dropped < 0) this.box.replaceChildren(...logs.map(line));
    else {
      for (let i = 0; i < dropped; i++) this.box.firstElementChild?.remove();
      this.box.append(...logs.slice(prev.length - dropped).map(line));
    }
    this.shown = logs;
    this.follow();
  }

  private follow() {
    if (this.stick) queueMicrotask(() => (this.box.scrollTop = this.box.scrollHeight));
  }
}

function line(l: LogLine) {
  const t = clock(l.time);
  return el(
    "div",
    { className: `line ${l.level}` },
    el("time", { textContent: t }),
    el("time", { className: "short", textContent: t.slice(3) }),
    el("span", { className: "src", textContent: l.source }),
    el("span", { className: "text", textContent: l.text }),
  );
}

if (!customElements.get("v1z-logs")) customElements.define("v1z-logs", Logs);

declare global {
  interface HTMLElementTagNameMap {
    "v1z-logs": Logs;
  }
}
