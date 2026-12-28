import { Bound, el, sheet } from "./dom";
import type { CuePoint, Playhead, Waveform } from "./gen/protocol";
import { bpm } from "./now";
import { clock, columnsOf, countdown, cueName, inkOn, positionAt } from "./track";

const LABEL_EM = 15;
const STEP_MS = 66;
const HOT = "#30d158";
const MEMORY = "#ff453a";

const css = sheet(`
.track { font-variant-numeric: tabular-nums; position: relative; height: var(--v1z-wave, 4.5em); overflow: hidden; border-radius: 4px; background: rgb(0 0 0 / 0.45); }
canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
.head { position: absolute; inset: 0; will-change: transform; }
.head::before { content: ""; position: absolute; top: 0; bottom: 0; left: -1px; width: 2px; background: #fff; box-shadow: 0 0 4px #000; }
.at, .rest { position: absolute; padding: 0 0.4em; border-radius: 3px; background: rgb(0 0 0 / 0.7); font-size: 0.85em; line-height: 1.45; white-space: nowrap; }
.at { left: 0.35em; top: calc(var(--v1z-wave, 4.5em) * 0.27); font-weight: 600; display: flex; align-items: baseline; gap: 0.5em; }
.next { color: var(--accent); font-size: 1.3em; line-height: 1; }
.next:empty { display: none; }
.flip .at { flex-direction: row-reverse; left: auto; right: calc(100% + 0.35em); }
.rest { right: 0.3em; bottom: 0.25em; color: var(--fg); }
`);

export class Wave extends Bound {
  private canvas = el("canvas");
  private next = el("span", { className: "next" });
  private time = el("span");
  private at = el("span", { className: "at" }, this.next, this.time);
  private line = el("div", { className: "head" }, this.at);
  private rest = el("span", { className: "rest" });
  private track = el("div", { className: "track" }, this.canvas, this.rest, this.line);
  private flip = 1;
  private resized = new ResizeObserver(() => this.draw());
  private shown?: Waveform;
  private head?: Playhead;
  private heard = 0;
  private timer = 0;

  constructor() {
    super(css);
    this.root.append(this.track);
  }

  connectedCallback() {
    super.connectedCallback();
    this.resized.observe(this.track);
  }

  disconnectedCallback() {
    this.resized.disconnect();
    this.run(false);
  }

  protected paint() {
    const { waveform, playhead } = this.ctl?.state ?? {};
    this.hidden = !waveform?.duration || !playhead;
    if (this.hidden) return this.run(false);
    const { beat, playing, position } = playhead!;
    if (!this.head || beat !== this.head.beat || playing !== this.head.playing || position !== this.head.position) this.heard = performance.now();
    this.head = playhead;
    if (waveform !== this.shown) {
      this.shown = waveform;
      this.draw();
    }
    this.rest.textContent = [`${bpm(this.ctl!.state.now.bpm)} BPM`, clock(waveform!.duration * 1000).slice(0, -2)].join(" · ");
    this.next.textContent = countdown(waveform!.cues, playhead!);
    this.run(playhead!.playing);
    this.move();
  }

  private run(on: boolean) {
    if (on === !!this.timer) return;
    clearInterval(this.timer);
    this.timer = on ? window.setInterval(() => this.move(), STEP_MS) : 0;
  }

  private move() {
    if (!this.head || !this.shown) return;
    const length = this.shown.duration * 1000;
    const at = Math.min(positionAt(this.head, performance.now() - this.heard), length);
    this.line.hidden = !this.head.position;
    this.line.style.transform = `translateX(${(at / length) * 100}%)`;
    this.line.classList.toggle("flip", at / length > this.flip);
    this.time.textContent = clock(at) + (this.head.beat ? ` · beat ${this.head.beat}` : "");
  }

  private draw() {
    const g = this.canvas.getContext("2d");
    const dpr = window.devicePixelRatio || 1;
    const w = Math.round(this.track.clientWidth * dpr);
    const h = Math.round(this.track.clientHeight * dpr);
    if (!g || !this.shown || !w || !h) return;
    [this.canvas.width, this.canvas.height] = [w, h];
    this.flip = 1 - (LABEL_EM * parseFloat(getComputedStyle(this.at).fontSize)) / this.track.clientWidth;
    const flag = Math.round(h * 0.24);
    this.drawColumns(g, columnsOf(this.shown.columns), w, h, h - flag);
    const length = this.shown.duration * 1000;
    let free = 0;
    for (const c of this.shown.cues) free = this.drawCue(g, c, (ms) => (ms / length) * w, h, flag, free);
  }

  private drawColumns(g: CanvasRenderingContext2D, columns: Uint8Array, w: number, h: number, tall: number) {
    const n = Math.floor(columns.length / 3);
    const loudest = columns.reduce((a, b) => Math.max(a, b), 1);
    for (let x = 0; x < w && n; x++) {
      const i = 3 * Math.floor((x * n) / w);
      const [r, green, b] = [columns[i], columns[i + 1], columns[i + 2]];
      const top = Math.max(r, green, b);
      if (!top) continue;
      const shade = (v: number) => Math.round((v / top) * 255);
      g.fillStyle = `rgb(${shade(r)} ${shade(green)} ${shade(b)})`;
      const bar = (top / loudest) * tall;
      g.fillRect(x, h - bar, 1, bar);
    }
  }

  private drawCue(g: CanvasRenderingContext2D, c: CuePoint, at: (ms: number) => number, h: number, flag: number, free: number): number {
    const x = at(c.time);
    const color = c.color || (c.hot ? HOT : MEMORY);
    g.fillStyle = color;
    if (c.end > c.time) {
      g.globalAlpha = 0.3;
      g.fillRect(x, 0, at(c.end) - x, h);
      g.globalAlpha = 1;
    }
    g.fillRect(x - 1, 0, 2, h);
    g.font = `600 ${Math.round(flag * 0.78)}px system-ui, sans-serif`;
    g.textBaseline = "middle";
    const text = c.hot || c.name ? cueName(c) : "";
    const wide = text ? g.measureText(text).width + flag * 0.5 : flag * 0.5;
    if (x < free) return free;
    g.fillRect(x, 0, wide, flag);
    g.fillStyle = inkOn(color);
    g.fillText(text, x + flag * 0.25, flag / 2);
    return x + wide;
  }
}

if (!customElements.get("v1z-wave")) customElements.define("v1z-wave", Wave);

declare global {
  interface HTMLElementTagNameMap {
    "v1z-wave": Wave;
  }
}
