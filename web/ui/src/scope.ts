import { Bound, el, sheet } from "./dom";
import type { Telemetry } from "./gen/protocol";
import { spectrum, waveform } from "./telemetry";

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

if (!customElements.get("v1z-scope")) customElements.define("v1z-scope", Scope);

declare global {
  interface HTMLElementTagNameMap {
    "v1z-scope": Scope;
  }
}
