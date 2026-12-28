import type { Param, Params } from "../layers";
import { type Color, hsla, type Pen } from "./pen";
import { mulberry } from "./random";
import type { Reading } from "./signal";

export interface Page {
  height: number;
  scale: number;
  width: number;
}

export interface Sketch {
  readonly id: string;
  readonly name: string;
  readonly params: readonly Param[];
  draw(pen: Pen, page: Page, reading: Reading, params: Params): void;
}

const ACCENT: Color = [10 / 255, 132 / 255, 1, 1];
const LINE = 1.5;
const TAU = Math.PI * 2;

export class Loom implements Sketch {
  readonly id = "loom";
  readonly name = "Loom";
  readonly params = [
    { id: "density", label: "Density", max: 1, min: 0, step: 0.05, value: 0.5 },
    { id: "threads", label: "Threads", max: 64, min: 2, step: 1, value: 16 },
    { id: "tension", label: "Tension", max: 1, min: 0, step: 0.05, value: 0.5 },
    { id: "drift", label: "Hue drift", max: 1, min: 0, step: 0.05, value: 0.5 },
  ];

  private static readonly SEGMENTS = 64;

  draw(pen: Pen, { height: h, scale, width: w }: Page, { follow, time: t }: Reading, { density, drift, tension, threads }: Params) {
    const amp = (1 - tension) * (0.04 + follow * 0.1) * w;
    const warps = Math.round(threads);
    const wefts = Math.round(4 + density * 20);
    const hue = (i: number, n: number, phase: number) => (i / n) * drift * 360 + t * 40 * drift + phase;
    const thread = (color: Color, at: (s: number) => [number, number]) => {
      let [x0, y0] = at(0);
      for (let i = 1; i <= Loom.SEGMENTS; i++) {
        const [x1, y1] = at(i / Loom.SEGMENTS);
        pen.line(x0, y0, x1, y1, LINE * scale, color);
        [x0, y0] = [x1, y1];
      }
    };
    for (let i = 0; i <= warps; i++) {
      thread(hsla(hue(i, warps, 0), 0.7, 0.62, 0.85), (s) => [(i / warps) * w + amp * Math.sin(s * TAU * 2 + i * 0.7 + t * 1.1), s * h]);
    }
    for (let j = 0; j <= wefts; j++) {
      thread(hsla(hue(j, wefts, 30), 0.7, 0.55, 0.6), (s) => [s * w, (j / wefts) * h + amp * 0.6 * Math.sin(s * TAU * 2 + j * 0.9 + t * 0.9)]);
    }
  }
}

export class Sand implements Sketch {
  readonly id = "sand";
  readonly name = "Sand";
  readonly params = [
    { id: "rate", label: "Rate", max: 4, min: 0, step: 0.1, value: 1 },
    { id: "grain", label: "Grain", max: 4, min: 0.5, step: 0.1, value: 2 },
  ];

  private grains: { bright: number; size: number; vx: number; vy: number; x: number; y: number }[];

  constructor(seed: number) {
    const next = mulberry(seed);
    this.grains = Array.from({ length: 720 }, () => ({
      x: next(),
      y: next(),
      size: 1 + next() * 1.6,
      bright: 0.25 + next() * 0.75,
      vx: (next() - 0.5) * 0.08,
      vy: 0.02 + next() * 0.1,
    }));
  }

  draw(pen: Pen, { height, scale, width }: Page, { dt, follow }: Reading, { grain, rate }: Params) {
    for (const g of this.grains) {
      g.x = wrap(g.x + g.vx * dt * rate);
      g.y = wrap(g.y + g.vy * dt * rate);
      const size = (g.size + follow * 1.5) * grain * scale;
      const v = g.bright * (0.6 + 0.4 * follow);
      pen.rect(g.x * width, g.y * height, size, size, [(96 + 119 * v) / 255, (80 + 105 * v) / 255, (56 + 82 * v) / 255, 1]);
    }
  }
}

export class Wave implements Sketch {
  readonly id = "wave";
  readonly name = "Wave";
  readonly params = [
    { id: "bars", label: "Bars", max: 128, min: 1, step: 1, value: 64 },
    { id: "span", label: "Span", max: 8, min: 0.1, step: 0.1, value: 2 },
  ];

  private static readonly HZ = 60;
  private static readonly SAMPLES = 8 * Wave.HZ + 1;

  private due = 0;
  private head = 0;
  private history = new Float32Array(Wave.SAMPLES);

  draw(pen: Pen, { height, width }: Page, { dt, follow, full, time }: Reading, { bars, span }: Params) {
    this.record(full, dt);
    const step = width / bars;
    for (let i = 0; i < bars; i++) {
      const v = this.ago(span * (1 - (i + 1) / bars));
      const amp = (0.25 + 0.75 * Math.min(1, v * 0.7 + follow * 0.6)) * height;
      pen.rect(i * step, height - amp, step * 0.75, amp, hsla((i / bars) * 220 + time * 30, 0.75, 0.55, 0.9));
    }
  }

  private record(value: number, dt: number) {
    this.due = Math.min(this.due + dt * Wave.HZ, Wave.SAMPLES);
    for (; this.due >= 1; this.due--) {
      this.head = (this.head + 1) % Wave.SAMPLES;
      this.history[this.head] = value;
    }
  }

  private ago(seconds: number) {
    const back = seconds * Wave.HZ;
    const i = Math.floor(back);
    const at = (n: number) => this.history[(this.head - Math.min(n, Wave.SAMPLES - 1) + Wave.SAMPLES) % Wave.SAMPLES];
    return at(i) + (at(i + 1) - at(i)) * (back - i);
  }
}

export class Landscape implements Sketch {
  readonly id = "landscape";
  readonly name = "Landscape";
  readonly params = [
    { id: "columns", label: "Columns", max: 128, min: 8, step: 1, value: 48 },
    { id: "react", label: "React", max: 1, min: 0, step: 0.05, value: 0.5 },
  ];

  private jitter: number[];

  constructor(seed: number) {
    this.jitter = Array.from({ length: 128 }, mulberry(seed));
  }

  draw(pen: Pen, { height, width }: Page, { follow, time }: Reading, { columns, react }: Params) {
    const step = width / columns;
    for (let i = 0; i < columns; i++) {
      const v = (0.5 + 0.4 * Math.sin(i * 0.4 + time * 0.5) + 0.1 * this.jitter[i]) * (1 + react * (follow - 0.5));
      pen.rect(i * step, height * (1 - v), step * 0.7, height * v, ACCENT);
    }
  }
}

export class E8 implements Sketch {
  readonly id = "e8";
  readonly name = "E8";
  readonly params = [
    { id: "reach", label: "Reach", max: 2, min: 0.25, step: 0.05, value: 1 },
    { id: "react", label: "React", max: 1, min: 0, step: 0.05, value: 0.5 },
  ];

  private static readonly LINK = 0.2;
  private points: [number, number][];

  constructor(seed: number) {
    const next = mulberry(seed);
    this.points = Array.from({ length: 40 }, () => [next() * 0.8 + 0.1, next() * 0.8 + 0.1]);
  }

  draw(pen: Pen, { height, scale, width }: Page, { follow }: Reading, { reach, react }: Params) {
    const link = E8.LINK * Math.min(width, height) * reach * (1 + react * (2 * follow - 1));
    const points = this.points.map(([x, y]) => [x * width, y * height]);
    points.forEach(([x0, y0], i) => {
      for (const [x1, y1] of points.slice(i + 1)) {
        const d = Math.hypot(x0 - x1, y0 - y1);
        if (d < link) pen.line(x0, y0, x1, y1, scale, [1, 1, 1, (1 - d / link) * 0.6]);
      }
    });
    const dot = 3.2 * scale;
    for (const [x, y] of points) pen.rect(x - dot / 2, y - dot / 2, dot, dot, [1, 1, 1, 0.85]);
  }
}

function wrap(v: number) {
  return v - Math.floor(v);
}
