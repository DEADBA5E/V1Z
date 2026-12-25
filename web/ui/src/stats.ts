import { Bound, el, meter, sheet } from "./dom";
import type { Telemetry } from "./gen/protocol";
import { MissedRate, spectrum, waveform } from "./telemetry";

const BUDGET_MS = 1000 / 60;


const statsCss = sheet(`
:host { font-variant-numeric: tabular-nums; }
.stats { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 0.3em 0.9em; align-items: center; }
.res { grid-column: 1 / -1; color: var(--dim); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
:host([wide]) .stats { grid-template-columns: auto repeat(4, minmax(0, 1fr)); }
:host([wide]) .res { grid-column: auto; }
.missed { color: var(--dim); white-space: nowrap; font-size: 0.9em; text-align: right; overflow: hidden; text-overflow: ellipsis; }
.missed b { color: var(--fg); font-weight: 400; }
.missed.bad b { color: var(--warn); }
@media (max-width: 360px) { .stats { font-size: 0.85em; gap: 0.3em 0.6em; } }
`);

export class Stats extends Bound {
  private res = el("span", { className: "res", textContent: "—" });
  private fps = meter("fps");
  private cpu = meter("cpu", true);
  private gpu = meter("gpu", true);
  private missedCount = el("b", { textContent: "0" });
  private missed = el("span", { className: "missed", title: "missed vblanks in the last minute" }, el("span", { textContent: "miss/min " }), this.missedCount);
  private rate = new MissedRate();

  constructor() {
    super(statsCss);
    this.root.append(el("div", { className: "stats" }, this.res, this.fps.root, this.cpu.root, this.gpu.root, this.missed));
  }

  protected paint() {
    this.res.textContent = this.ctl?.state.output.split(" · ")[0] || "—";
  }

  protected frame(t: Telemetry) {
    this.fps.set(t.fps / 60, t.fps.toFixed(0));
    this.cpu.set(t.cpu_ms / BUDGET_MS, t.cpu_ms.toFixed(1));
    this.gpu.set(t.gpu_ms / BUDGET_MS, t.gpu_ms.toFixed(1));
    const n = this.rate.push(performance.now(), t.missed);
    this.missedCount.textContent = String(n);
    this.missed.classList.toggle("bad", n > 0);
  }
}

const scopeCss = sheet(`
.audio { display: flex; align-items: center; gap: 0.5em; height: 2.6em; min-width: 0; }
.bar { position: relative; width: 1.3em; height: 100%; border-radius: 3px; background: rgb(255 255 255 / 0.08); overflow: hidden; flex: none; }
.bar i { position: absolute; left: 0; right: 0; bottom: 0; height: 0; background: linear-gradient(0deg, #4f8cff, #c86bff); }
.bar span { position: absolute; left: 0; right: 0; bottom: 0.1em; text-align: center; font-size: 0.7em; line-height: 1; }
canvas { flex: 1; min-width: 0; height: 100%; margin-left: 0.3em; border: 1px solid var(--line); border-radius: 6px; background: rgb(0 0 0 / 0.25); }
.tag { max-width: 40%; overflow: hidden; text-overflow: ellipsis; }
`);

export class Scope extends Bound {
  private bars = (["B", "M", "T"] as const).map((label) => {
    const fill = el("i");
    return { root: el("span", { className: "bar" }, fill, el("span", { textContent: label })), fill };
  });
  private canvas = el("canvas");
  private source = el("span", { className: "tag" });

  constructor() {
    super(scopeCss);
    this.root.append(el("div", { className: "audio" }, ...this.bars.map((b) => b.root), this.canvas, this.source));
  }

  protected paint() {
    this.source.textContent = this.ctl?.state.audio ?? "";
    this.source.title = this.source.textContent;
  }

  protected frame(t: Telemetry) {
    [t.bass, t.mid, t.treb].forEach((v, i) => (this.bars[i].fill.style.height = `${Math.max(0, Math.min(1, v / 2)) * 100}%`));
    const c = this.canvas;
    const g = c.getContext("2d");
    if (!g) return;
    const dpr = window.devicePixelRatio || 1;
    const w = Math.round(c.clientWidth * dpr);
    const h = Math.round(c.clientHeight * dpr);
    if (c.width !== w || c.height !== h) [c.width, c.height] = [w, h];
    g.clearRect(0, 0, w, h);
    const spec = spectrum(t);
    const bw = w / Math.max(1, spec.length);
    g.fillStyle = "rgba(120, 180, 255, 0.45)";
    spec.forEach((v, i) => {
      const bh = (v / 255) * h;
      g.fillRect(i * bw, h - bh, Math.max(1, bw - 0.5), bh);
    });
    const wave = waveform(t);
    g.strokeStyle = "rgba(255, 255, 255, 0.9)";
    g.lineWidth = dpr;
    g.beginPath();
    wave.forEach((v, i) => {
      const x = (i / Math.max(1, wave.length - 1)) * w;
      const y = h / 2 - (v / 128) * (h / 2);
      if (i) g.lineTo(x, y);
      else g.moveTo(x, y);
    });
    g.stroke();
  }
}

if (!customElements.get("v1z-stats")) customElements.define("v1z-stats", Stats);
if (!customElements.get("v1z-scope")) customElements.define("v1z-scope", Scope);

declare global {
  interface HTMLElementTagNameMap {
    "v1z-stats": Stats;
    "v1z-scope": Scope;
  }
}
