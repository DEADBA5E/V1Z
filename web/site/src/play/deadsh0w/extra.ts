import type { Param, Params } from "../layers";
import { type Color, hsla, type Pen } from "./pen";
import { mulberry } from "./random";
import type { Reading } from "./signal";
import type { Page, Sketch } from "./sketches";

const TAU = Math.PI * 2;

function clamp(v: number, min: number, max: number) {
  return Math.min(max, Math.max(min, v));
}

function circle(pen: Pen, cx: number, cy: number, r: number, width: number, color: Color, segments = 48) {
  let [x0, y0] = [cx + r, cy];
  for (let i = 1; i <= segments; i++) {
    const a = (i / segments) * TAU;
    const x1 = cx + r * Math.cos(a);
    const y1 = cy + r * Math.sin(a);
    pen.line(x0, y0, x1, y1, width, color);
    [x0, y0] = [x1, y1];
  }
}

function disc(pen: Pen, cx: number, cy: number, r: number, color: Color, steps = 24) {
  const n = Math.max(4, steps);
  const w = (2 * r) / n + 1;
  for (let i = 0; i <= n; i++) {
    const y = cy - r + (2 * r * i) / n;
    const half = Math.sqrt(Math.max(0, r * r - (y - cy) * (y - cy)));
    pen.line(cx - half, y, cx + half, y, w, color);
  }
}

function loop(pen: Pen, pts: [number, number][], width: number, color: Color) {
  for (let i = 0; i < pts.length; i++) {
    const [x0, y0] = pts[i];
    const [x1, y1] = pts[(i + 1) % pts.length];
    pen.line(x0, y0, x1, y1, width, color);
  }
}

// the middle band, rebuilt from the three the signal already exposes
const midOf = (full: number, high: number, low: number) => clamp(3 * full - low - high, 0, 1);

// ---------------------------------------------------------------------------
// Burn the Borders: a graticule globe whose country borders catch at the coast
// and burn inland at one speed, an ember front leaving an ash gap behind it. A
// drop snaps the borders back whole; a breakdown stops the burn where it stands.
// ---------------------------------------------------------------------------

const RAD = Math.PI / 180;
const R_KM = 6371;
const GLOW_KM = 420;
const ASH_KM = 650;
const LON0 = 10;
const LAT0 = 20;

type Vec = [number, number, number];

const vec = (lon: number, lat: number): Vec => {
  const l = lon * RAD;
  const p = lat * RAD;
  return [Math.cos(p) * Math.sin(l), Math.sin(p), Math.cos(p) * Math.cos(l)];
};

const slerp = (a: Vec, b: Vec, t: number): Vec => {
  const d = Math.acos(clamp(a[0] * b[0] + a[1] * b[1] + a[2] * b[2], -1, 1));
  if (d < 1e-9) return [...a];
  const s = Math.sin(d);
  const k0 = Math.sin((1 - t) * d) / s;
  const k1 = Math.sin(t * d) / s;
  return [a[0] * k0 + b[0] * k1, a[1] * k0 + b[1] * k1, a[2] * k0 + b[2] * k1];
};

const ll = (v: Vec): [number, number] => [Math.atan2(v[0], v[2]) / RAD, Math.asin(clamp(v[1], -1, 1)) / RAD];

interface Globe {
  borders: { pts: Vec[]; t: number[] }[];
  coasts: Vec[][];
  grat: Vec[][];
  maxT: number;
}

const CAPS: { lon: number; lat: number; radius: number; borders: number }[] = [
  { lon: 18, lat: 14, radius: 42, borders: 4 },
  { lon: -78, lat: 12, radius: 38, borders: 3 },
  { lon: 92, lat: 18, radius: 48, borders: 4 },
];

function capAxis(c: { lon: number; lat: number }): Vec {
  return vec(c.lon, c.lat);
}

function capPoint(axis: Vec, rho: number, az: number): Vec {
  const a = axis;
  const e = Math.abs(a[1]) > 0.95 ? ([1, 0, 0] as Vec) : ([0, 1, 0] as Vec);
  const u: Vec = [a[1] * e[2] - a[2] * e[1], a[2] * e[0] - a[0] * e[2], a[0] * e[1] - a[1] * e[0]];
  const ul = Math.hypot(...u) || 1;
  const vv: Vec = [u[0] / ul, u[1] / ul, u[2] / ul];
  const w: Vec = [a[1] * vv[2] - a[2] * vv[1], a[2] * vv[0] - a[0] * vv[2], a[0] * vv[1] - a[1] * vv[0]];
  const ca = Math.cos(rho);
  const sa = Math.sin(rho);
  const c = Math.cos(az);
  const s = Math.sin(az);
  return [a[0] * ca + (vv[0] * c + w[0] * s) * sa, a[1] * ca + (vv[1] * c + w[1] * s) * sa, a[2] * ca + (vv[2] * c + w[2] * s) * sa];
}

function geometry(): Globe {
  const coasts: Vec[][] = [];
  const grat: Vec[][] = [];
  const borders: { pts: Vec[]; t: number[] }[] = [];
  for (let lon = -180; lon < 180; lon += 30) {
    const line: Vec[] = [];
    for (let lat = -90; lat <= 90; lat += 3) line.push(vec(lon, lat));
    grat.push(line);
  }
  for (let lat = -75; lat <= 75; lat += 30) {
    const line: Vec[] = [];
    for (let lon = -180; lon <= 180; lon += 3) line.push(vec(lon, lat));
    grat.push(line);
  }
  for (const c of CAPS) {
    const axis = capAxis(c);
    const rho = c.radius * RAD;
    const coast: Vec[] = [];
    for (let i = 0; i <= 64; i++) coast.push(capPoint(axis, rho, (i / 64) * TAU));
    coasts.push(coast);
    for (let b = 0; b < c.borders; b++) {
      const az = (b / c.borders) * TAU + 0.4;
      const from = capPoint(axis, rho, az);
      const to = slerp(from, axis, 0.55);
      const pts: Vec[] = [];
      for (let k = 0; k <= 24; k++) pts.push(slerp(from, to, k / 24));
      const t = pts.map((_, k) => (k / 24) * (rho * 0.55) * R_KM);
      borders.push({ pts, t });
    }
  }
  return { borders, coasts, grat, maxT: Math.max(...borders.map((b) => b.t[b.t.length - 1])) };
}

export class BurnBorders implements Sketch {
  readonly id = "burnborders";
  readonly name = "BurnBorders";
  readonly params: Param[] = [
    { id: "speed", label: "Speed", max: 4, min: 0.2, step: 0.1, value: 1 },
    { id: "glow", label: "Glow", max: 2, min: 0.5, step: 0.05, value: 1 },
    { id: "react", label: "React", max: 1, min: 0, step: 0.05, value: 0.5 },
  ];

  private static geo?: Globe;
  private burn = 0;
  private frozen = false;

  draw(pen: Pen, { height, scale, width }: Page, { breakdown, dt, drop, low }: Reading, { glow, react, speed }: Params) {
    const geo = (BurnBorders.geo ??= geometry());
    if (drop) {
      this.burn = 0;
      this.frozen = false;
    } else if (breakdown) {
      this.frozen = true;
    }
    if (!this.frozen) this.burn += dt * (geo.maxT / 20) * speed;

    const R = Math.min(width, height) * 0.46;
    const cx = width / 2;
    const cy = height / 2;
    const cl = Math.cos(LON0 * RAD);
    const sl = Math.sin(LON0 * RAD);
    const cp = Math.cos(LAT0 * RAD);
    const sp = Math.sin(LAT0 * RAD);
    const project = (v: Vec): [number, number] | undefined => {
      const x = v[0] * cl - v[2] * sl;
      const z = v[0] * sl + v[2] * cl;
      const y2 = v[1] * cp - z * sp;
      const z2 = v[1] * sp + z * cp;
      if (z2 <= 0) return undefined;
      return [cx + x * R, cy - y2 * R];
    };
    const stroke = (lines: Vec[][], width: number, color: Color) => {
      for (const line of lines) {
        let prev: [number, number] | undefined;
        for (const v of line) {
          const p = project(v);
          if (p && prev) pen.line(prev[0], prev[1], p[0], p[1], width, color);
          prev = p;
        }
      }
    };

    stroke(geo.grat, scale, [42 / 255, 37 / 255, 34 / 255, 0.8]);
    stroke(geo.coasts, 1.1 * scale, [139 / 255, 130 / 255, 122 / 255, 1]);
    circle(pen, cx, cy, R, 0.9 * scale, [58 / 255, 51 / 255, 46 / 255, 1], 80);

    const T = this.burn;
    const glowKm = GLOW_KM * glow;
    const breathe = 0.85 + 0.3 * low * react;
    for (const b of geo.borders) {
      for (let k = 1; k < b.pts.length; k++) {
        const a = project(b.pts[k - 1]);
        const q = project(b.pts[k]);
        if (!a || !q) continue;
        const t = (b.t[k - 1] + b.t[k]) / 2;
        const h = T - t;
        if (h < 0) {
          pen.line(a[0], a[1], q[0], q[1], 1.4 * scale, [214 / 255, 116 / 255, 48 / 255, 0.92]);
        } else if (h <= glowKm) {
          const heat = 1 - h / glowKm;
          const r = 1;
          const g = 0.16 + 0.74 * heat * heat;
          const bl = 0.04 + 0.62 * heat ** 4;
          pen.line(a[0], a[1], q[0], q[1], (0.9 + 1.6 * heat) * scale, [r, g, bl, (0.25 + 0.75 * heat) * breathe]);
        } else if (h <= glowKm + ASH_KM) {
          const f = 1 - (h - glowKm) / ASH_KM;
          pen.line(a[0], a[1], q[0], q[1], scale, [120 / 255, 112 / 255, 104 / 255, 0.35 * f]);
        }
      }
    }
  }
}

// ---------------------------------------------------------------------------
// Seismograph: the three bands written like a helicorder — one scrolling trace
// per band, newest at the playhead on the right.
// ---------------------------------------------------------------------------

class History {
  private head = 0;
  private readonly data: Float32Array;

  constructor(private readonly length: number) {
    this.data = new Float32Array(length);
  }

  push(v: number) {
    this.head = (this.head + 1) % this.length;
    this.data[this.head] = v;
  }

  at(i: number) {
    const back = Math.min(Math.max(0, i | 0), this.length - 1);
    return this.data[(this.head - back + this.length) % this.length];
  }
}

export class Seismograph implements Sketch {
  readonly id = "seismograph";
  readonly name = "Seismograph";
  readonly params: Param[] = [
    { id: "gain", label: "Gain", max: 2, min: 0.25, step: 0.05, value: 1 },
    { id: "span", label: "Span", max: 8, min: 0.5, step: 0.1, value: 3 },
  ];

  private readonly low = new History(360);
  private readonly mid = new History(360);
  private readonly high = new History(360);
  private due = 0;

  draw(pen: Pen, { height, scale, width }: Page, reading: Reading, { gain, span }: Params) {
    this.record(reading, 60);
    const rows = 3;
    const gutter = height * 0.06;
    const rowH = (height - gutter * 2) / rows;
    const base = height - gutter;
    const inks: Color[] = [
      [181 / 255, 137 / 255, 0 / 255, 0.9],
      [42 / 255, 161 / 255, 152 / 255, 0.9],
      [211 / 255, 54 / 255, 130 / 255, 0.9],
    ];
    const history = [this.low, this.mid, this.high];
    for (let r = 0; r < rows; r++) {
      const yb = base - r * rowH;
      const color = inks[r];
      const trace = history[r];
      const amp = rowH * 0.36 * gain;
      const samples = Math.min(240, Math.max(8, Math.round(width / 4)));
      for (let i = 0; i < samples; i++) {
        const x0 = width - (i / (samples - 1)) * width;
        const x1 = width - ((i + 1) / (samples - 1)) * width;
        const v0 = this.ago(trace, (i / (samples - 1)) * span);
        const v1 = this.ago(trace, ((i + 1) / (samples - 1)) * span);
        pen.line(x0, yb - v0 * amp, x1, yb - v1 * amp, scale, color);
      }
      pen.line(0, yb - rowH * 0.5, width, yb - rowH * 0.5, scale, [1, 1, 1, 0.06]);
    }
    if (reading.drop) pen.line(width - scale, 0, width - scale, height, 3 * scale, [211 / 255, 54 / 255, 130 / 255, 0.8]);
  }

  private record({ dt, full, high, low }: Reading, hz: number) {
    this.due = Math.min(this.due + dt * hz, 360);
    for (; this.due >= 1; this.due--) {
      this.low.push(low);
      this.mid.push(midOf(full, high, low));
      this.high.push(high);
    }
  }

  private ago(history: History, seconds: number) {
    const i = Math.floor(seconds * 60);
    const f = seconds * 60 - i;
    return history.at(i) + (history.at(i + 1) - history.at(i)) * f;
  }
}

// ---------------------------------------------------------------------------
// Orrery: a body carried round a sun, one circuit per phrase-length.
// ---------------------------------------------------------------------------

export class Orrery implements Sketch {
  readonly id = "orrery";
  readonly name = "Orrery";
  readonly params: Param[] = [
    { id: "period", label: "Period", max: 32, min: 4, step: 0.5, value: 16 },
    { id: "body", label: "Body", max: 1, min: 0.2, step: 0.05, value: 0.42 },
  ];

  private kicks: { age: number; seed: number }[] = [];

  draw(pen: Pen, { height, scale, width }: Page, { dt, drop, kick, time }: Reading, { body, period }: Params) {
    const cx = width / 2;
    const cy = height / 2;
    const R = Math.min(width, height) * 0.36;
    const sun = [cx, cy] as const;
    disc(pen, cx, cy, R * 0.14, [181 / 255, 137 / 255, 0 / 255, 1]);
    circle(pen, cx, cy, R, scale, [1, 1, 1, 0.16], 96);
    const ticks = 8;
    for (let i = 0; i < ticks; i++) {
      const a = (i / ticks) * TAU;
      const inner = R * (i === 0 ? 0.88 : 0.94);
      pen.line(cx + Math.cos(a) * inner, cy + Math.sin(a) * inner, cx + Math.cos(a) * R, cy + Math.sin(a) * R, scale * (i === 0 ? 2 : 1), [1, 1, 1, i === 0 ? 0.6 : 0.25]);
    }
    const orb = (time / period) * TAU;
    const bx = cx + Math.cos(orb) * R;
    const by = cy + Math.sin(orb) * R;
    pen.line(sun[0], sun[1], bx, by, scale, [1, 1, 1, 0.22]);
    const br = R * 0.16 * body;
    circle(pen, bx, by, br, 1.2 * scale, [42 / 255, 161 / 255, 152 / 255, 1], 24);
    disc(pen, bx, by, br * 0.6, [42 / 255, 161 / 255, 152 / 255, 0.5]);
    if (kick && !drop) this.kicks.push({ age: 0, seed: (time * 997) >>> 0 });
    if (drop) this.kicks.push({ age: 0, seed: (time * 991) >>> 0 });
    for (const k of this.kicks) k.age += dt;
    this.kicks = this.kicks.filter((k) => k.age < 1);
    for (const k of this.kicks) {
      const next = mulberry(k.seed);
      const u = k.age;
      for (let i = 0; i < 6; i++) {
        const a = next() * TAU;
        const d = br + (1 - Math.exp(-u * 4)) * R * 0.3;
        const sx = bx + Math.cos(a) * d;
        const sy = by + Math.sin(a) * d;
        pen.line(bx, by, sx, sy, (1 - u) * 2 * scale, [211 / 255, 54 / 255, 130 / 255, 1 - u]);
      }
    }
  }
}

// ---------------------------------------------------------------------------
// Desk: three groups of parallel lines (one per band), each line's length that
// band's energy, run like a lighting desk. A drop inverts the polarity.
// ---------------------------------------------------------------------------

export class Desk implements Sketch {
  readonly id = "desk";
  readonly name = "Desk";
  readonly params: Param[] = [
    { id: "zoom", label: "Zoom", max: 2, min: 0.2, step: 0.05, value: 1 },
    { id: "rows", label: "Rows", max: 16, min: 2, step: 1, value: 8 },
  ];

  private negative = false;
  private readonly low = new History(32);
  private readonly mid = new History(32);
  private readonly high = new History(32);
  private due = 0;

  draw(pen: Pen, { height, scale, width }: Page, reading: Reading, { rows, zoom }: Params) {
    if (reading.drop) this.negative = !this.negative;
    this.record(reading);
    const K = Math.max(2, Math.round(rows));
    const groups = 3;
    const m = height * 0.04;
    const gh = (height - m * 2) / groups;
    const inks: Color[] = this.negative
      ? [[253 / 255, 246 / 255, 227 / 255, 0.9], [253 / 255, 246 / 255, 227 / 255, 0.7], [253 / 255, 246 / 255, 227 / 255, 0.5]]
      : [[181 / 255, 137 / 255, 0 / 255, 0.9], [42 / 255, 161 / 255, 152 / 255, 0.9], [211 / 255, 54 / 255, 130 / 255, 0.9]];
    const history = [this.low, this.mid, this.high];
    for (let g = 0; g < groups; g++) {
      const center = m + (g + 0.5) * gh;
      const pitch = (gh * 0.92) / (2 * K - 1);
      for (let j = -(K - 1); j <= K - 1; j++) {
        const v = history[g].at(Math.abs(j));
        const len = width * (0.02 + 0.98 * v) * 0.48 * zoom;
        const y = center + j * pitch;
        pen.line(width / 2 - len, y, width / 2 + len, y, Math.max(1, pitch * (0.08 + 0.8 * v)), inks[g]);
      }
    }
    void scale;
  }

  private record({ dt, full, high, low }: Reading) {
    this.due = Math.min(this.due + dt * 30, 32);
    for (; this.due >= 1; this.due--) {
      this.low.push(low);
      this.mid.push(midOf(full, high, low));
      this.high.push(high);
    }
  }
}

// ---------------------------------------------------------------------------
// 3D Bands: the three bands as three walls stood at their own depth, read like
// a depth gauge.
// ---------------------------------------------------------------------------

export class Bands3D implements Sketch {
  readonly id = "bands3d";
  readonly name = "Bands3D";
  readonly params: Param[] = [
    { id: "window", label: "Window", max: 6, min: 0.5, step: 0.1, value: 3 },
    { id: "gain", label: "Gain", max: 2, min: 0.25, step: 0.05, value: 1 },
  ];

  private readonly bands: History[] = [new History(360), new History(360), new History(360)];
  private due = 0;

  draw(pen: Pen, { height, scale, width }: Page, reading: Reading, { gain, window }: Params) {
    this.record(reading);
    const horizon = height * 0.32;
    const vx = width / 2;
    pen.line(0, horizon, width, horizon, scale, [1, 1, 1, 0.3]);
    for (let r = 0; r <= 6; r++) {
      const z = r / 6;
      const y = horizon + (height - horizon) * z * 0.98;
      pen.line(0, y, width, y, scale, [1, 1, 1, 0.08 + 0.1 * z]);
    }
    for (let c = -4; c <= 4; c++) {
      pen.line(vx + c * (width / 4) * 0.35, horizon, vx + c * (width / 4) * 2, height, scale, [1, 1, 1, 0.06]);
    }
    const depth = [0.42, 0.66, 0.9];
    const colors: Color[] = [[181 / 255, 137 / 255, 0 / 255, 0.9], [42 / 255, 161 / 255, 152 / 255, 0.9], [211 / 255, 54 / 255, 130 / 255, 0.9]];
    const N = 96;
    for (let b = 0; b < 3; b++) {
      const z = depth[b];
      const baseY = horizon + (height - horizon * 0.55) * (1 - z);
      const hScale = height * 0.54 * (1 - 0.45 * z) * gain;
      const color = colors[b];
      const trace = this.bands[b];
      let px = 0;
      let py = baseY;
      for (let i = 0; i <= N; i++) {
        const x = (i / N) * width;
        const v = this.ago(trace, ((N - i) / N) * window);
        const top = baseY - v * hScale;
        pen.rect(x, top, (width / N) * 0.7, baseY - top, color);
        if (i > 0) pen.line(px, py, x, top, scale, color);
        px = x;
        py = top;
      }
      pen.line(0, baseY, width, baseY, scale, [1, 1, 1, 0.16]);
    }
    if (reading.drop) pen.line(width - scale, horizon, width - scale, height, 3 * scale, [181 / 255, 137 / 255, 0 / 255, 0.8]);
  }

  private record({ dt, full, high, low }: Reading) {
    this.due = Math.min(this.due + dt * 60, 360);
    for (; this.due >= 1; this.due--) {
      this.bands[0].push(low);
      this.bands[1].push(midOf(full, high, low));
      this.bands[2].push(high);
    }
  }

  private ago(history: History, seconds: number) {
    const i = Math.floor(seconds * 60);
    const f = seconds * 60 - i;
    return history.at(i) + (history.at(i + 1) - history.at(i)) * f;
  }
}

// ---------------------------------------------------------------------------
// Level of Detail: one wireframe sphere, decimated a level each drop.
// ---------------------------------------------------------------------------

type P3 = [number, number, number];

function polyEdges(verts: P3[]): [number, number][] {
  let e = Infinity;
  for (let i = 0; i < verts.length; i++) for (let j = i + 1; j < verts.length; j++) {
    const d = (verts[i][0] - verts[j][0]) ** 2 + (verts[i][1] - verts[j][1]) ** 2 + (verts[i][2] - verts[j][2]) ** 2;
    if (d > 1e-9 && d < e) e = d;
  }
  const out: [number, number][] = [];
  for (let i = 0; i < verts.length; i++) for (let j = i + 1; j < verts.length; j++) {
    const d = (verts[i][0] - verts[j][0]) ** 2 + (verts[i][1] - verts[j][1]) ** 2 + (verts[i][2] - verts[j][2]) ** 2;
    if (Math.abs(d - e) < 1e-6) out.push([i, j]);
  }
  return out;
}

const PHI = (1 + Math.sqrt(5)) / 2;

function meshes(): [number, number][][] {
  const ico: P3[] = [];
  for (const a of [-1, 1]) for (const b of [-PHI, PHI]) ico.push([0, a, b], [a, b, 0], [b, 0, a]);
  const octa: P3[] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
  const tetra: P3[] = [[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]].map((p) => [p[0] / Math.sqrt(3), p[1] / Math.sqrt(3), p[2] / Math.sqrt(3)]);
  const norm = (v: P3): P3 => {
    const l = Math.hypot(...v) || 1;
    return [v[0] / l, v[1] / l, v[2] / l];
  };
  return [ico.map(norm), octa, tetra].map(polyEdges);
}

export class LevelOfDetail implements Sketch {
  readonly id = "levelofdetail";
  readonly name = "LevelOfDetail";
  readonly params: Param[] = [
    { id: "scale", label: "Scale", max: 1.6, min: 0.5, step: 0.05, value: 1 },
    { id: "spin", label: "Spin", max: 2, min: 0, step: 0.05, value: 1 },
  ];

  private static edges = meshes();
  private level = 0;

  draw(pen: Pen, { height, scale, width }: Page, { drop, full, time }: Reading, { scale: sc, spin }: Params) {
    if (drop) this.level = (this.level + 1) % LevelOfDetail.edges.length;
    const edges = LevelOfDetail.edges[this.level];
    const verts = this.vertices(this.level);
    const S = Math.min(width, height) * 0.4 * sc;
    const ox = width / 2;
    const oy = height / 2;
    const tilt = 23.44 * RAD;
    const yaw = time * 0.4 * spin;
    const ca = Math.cos(yaw);
    const sa = Math.sin(yaw);
    const ct = Math.cos(tilt);
    const st = Math.sin(tilt);
    const glow = 0.55 + 0.45 * full;
    for (const [a, b] of edges) {
      const q = (v: P3): [number, number] => {
        const x = v[0] * ca + v[2] * sa;
        const z = -v[0] * sa + v[2] * ca;
        const y = v[1];
        return [ox + x * S, oy - (y * ct - z * st) * S];
      };
      const p = q(verts[a]);
      const r = q(verts[b]);
      pen.line(p[0], p[1], r[0], r[1], Math.max(1, width * 0.0014), [1, 1, 1, Math.min(1, glow)]);
    }
    void scale;
  }

  private vertices(level: number): P3[] {
    const ico: P3[] = [];
    for (const a of [-1, 1]) for (const b of [-PHI, PHI]) ico.push([0, a, b], [a, b, 0], [b, 0, a]);
    const octa: P3[] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
    const tetra: P3[] = [[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]].map((p) => [p[0] / Math.sqrt(3), p[1] / Math.sqrt(3), p[2] / Math.sqrt(3)]);
    const norm = (v: P3): P3 => {
      const l = Math.hypot(...v) || 1;
      return [v[0] / l, v[1] / l, v[2] / l];
    };
    return [ico.map(norm), octa, tetra][level];
  }
}

// ---------------------------------------------------------------------------
// Chaos Sine: the chaos game run by a three-phase sine, grains pouring a
// Sierpinski gasket in green phosphor.
// ---------------------------------------------------------------------------

const H3 = Math.sqrt(3) / 2;
const VN: [number, number][] = [[0.5, H3], [0, 0], [1, 0]];
const STEP = 2.39996323;
const JIT = 2.4;
const MAX_GRAINS = 24000;
const BASE_GRAINS = 12000;

function gasket() {
  const X = new Float32Array(MAX_GRAINS);
  const Y = new Float32Array(MAX_GRAINS);
  let s = 0x2f6e2b1 | 0;
  const rnd = () => {
    s ^= s << 13;
    s ^= s >>> 17;
    s ^= s << 5;
    return (s >>> 0) / 4294967296;
  };
  let phi = 0;
  let px = VN[0][0];
  let py = VN[0][1];
  for (let i = 0; i < MAX_GRAINS; i++) {
    phi = (phi + STEP + (rnd() - 0.5) * JIT) % TAU;
    let best = 0;
    let bv = -2;
    for (let k = 0; k < 3; k++) {
      const v = Math.sin(phi + (k * TAU) / 3);
      if (v > bv) {
        bv = v;
        best = k;
      }
    }
    const q = VN[best];
    px = (px + q[0]) / 2;
    py = (py + q[1]) / 2;
    X[i] = px;
    Y[i] = py;
  }
  return { X, Y };
}

export class ChaosSine implements Sketch {
  readonly id = "chaossine";
  readonly name = "ChaosSine";
  readonly params: Param[] = [
    { id: "density", label: "Density", max: 2, min: 0, step: 0.05, value: 1 },
  ];

  private static geo?: { X: Float32Array; Y: Float32Array };
  private sinceDrop = 0;

  draw(pen: Pen, { height, scale, width }: Page, { dt, drop, full, high, low }: Reading, { density }: Params) {
    if (drop) this.sinceDrop = 0;
    this.sinceDrop += dt;
    const geo = (ChaosSine.geo ??= gasket());
    const u = clamp(this.sinceDrop / 24, 0, 1);
    const n = Math.min(MAX_GRAINS, Math.round(BASE_GRAINS * u ** 3.2 * density));

    const s = Math.min(height * 0.56, width * 0.5 * H3);
    const ax = width / 2;
    const ay = height * 0.08;
    const V: [number, number][] = [[ax, ay], [ax - s / 2, ay + s], [ax + s / 2, ay + s]];
    const toX = (nx: number) => ax - s / 2 + nx * s;
    const toY = (ny: number) => ay + ny * (s / H3);
    const dot = Math.max(1, s * 0.004);
    const GREEN: Color = [0.2, 1, 0.27, 0.9];
    for (let i = 0; i < n; i++) {
      const hot = i >= n - 500;
      const a = hot ? 0.9 : 0.35;
      pen.rect(toX(geo.X[i]) - dot / 2, toY(geo.Y[i]) - dot / 2, dot, dot, [GREEN[0], GREEN[1], GREEN[2], a]);
    }
    const pads = [high, low, midOf(full, high, low)];
    V.forEach(([vx, vy], k) => {
      const r = Math.max(3, width * 0.008) * (1 + 0.3 * pads[k]);
      circle(pen, vx, vy, r, scale, [0.6, 1, 0.72, 0.5], 16);
    });
    // three sine lanes, 120 degrees apart, beneath the triangle
    const pw = s * 0.62;
    const ph = height * 0.12;
    const px0 = ax - pw / 2;
    const py0 = ay + s + height * 0.04;
    for (let k = 0; k < 3; k++) {
      const ly = py0 + (ph / 3) * k + ph / 6;
      const amp = ph * 0.28;
      for (let i = 0; i < 120; i++) {
        const a = (i / 120) * TAU;
        const x0 = px0 + (i / 120) * pw;
        const x1 = px0 + ((i + 1) / 120) * pw;
        pen.line(x0, ly - Math.sin(a + (k * TAU) / 3) * amp, x1, ly - Math.sin(a + ((i + 1) / 120) * TAU + (k * TAU) / 3) * amp, scale, [0.2, 1, 0.27, 0.35 + (k === 1 ? 0.4 : 0)]);
      }
    }
  }
}

// ---------------------------------------------------------------------------
// Marbling: concentric ink rings combed and swirled — suminagashi by its maps.
// ---------------------------------------------------------------------------

export class Marbling implements Sketch {
  readonly id = "marbling";
  readonly name = "Marbling";
  readonly params: Param[] = [
    { id: "comb", label: "Comb", max: 2, min: 0, step: 0.05, value: 1 },
    { id: "swirl", label: "Swirl", max: 2, min: 0, step: 0.05, value: 0.8 },
    { id: "ink", label: "Ink", max: 2, min: 0.5, step: 0.05, value: 1 },
  ];

  private rings = 4;

  draw(pen: Pen, { height, scale, width }: Page, { drop, kick, low, time }: Reading, { comb, ink, swirl }: Params) {
    if (drop) this.rings = 4;
    if (kick && !drop) this.rings = Math.min(48, this.rings + 1);
    const side = Math.min(width, height);
    const ox = (width - side) / 2;
    const oy = (height - side) / 2;
    const cx = ox + side * 0.5 + Math.sin(time * 0.13) * side * 0.04;
    const cy = oy + side * 0.5 + Math.cos(time * 0.11) * side * 0.04;
    const r0 = side * 0.05 * ink;
    const S = 96;
    const combFreq = 6;
    const phase = time * 0.4;
    const breathe = 0.6 + 0.4 * low;
    for (let ring = 0; ring < this.rings; ring++) {
      const r = r0 * (1 + ring * 0.14);
      const hue = (ring * 47) % 360;
      const color = hsla(hue, 0.65, 0.6, 0.9);
      for (let i = 0; i < S; i++) {
        const a0 = (i / S) * TAU;
        const a1 = ((i + 1) / S) * TAU;
        const p0 = this.map(Math.cos(a0) * r, Math.sin(a0) * r, comb * breathe, swirl, phase, r);
        const p1 = this.map(Math.cos(a1) * r, Math.sin(a1) * r, comb * breathe, swirl, phase, r);
        pen.line(cx + p0[0], cy + p0[1], cx + p1[0], cy + p1[1], scale, color);
      }
    }
  }

  private map(x: number, y: number, comb: number, swirl: number, phase: number, r: number): [number, number] {
    const cx = x + comb * 0.35 * Math.sin(y * 6 + phase);
    const rot = swirl * 0.6 * Math.exp(-r * 2.2);
    const ca = Math.cos(rot);
    const sa = Math.sin(rot);
    return [cx * ca - y * sa, cx * sa + y * ca];
  }
}

// ---------------------------------------------------------------------------
// Faraday: a liquid dish of standing waves — a honeycomb lattice that condenses
// out of the flat liquid as the energy passes the threshold.
// ---------------------------------------------------------------------------

export class Faraday implements Sketch {
  readonly id = "faraday";
  readonly name = "Faraday";
  readonly params: Param[] = [
    { id: "threshold", label: "Threshold", max: 1, min: 0, step: 0.05, value: 0.35 },
    { id: "scale", label: "Scale", max: 2, min: 0.5, step: 0.05, value: 1 },
  ];

  draw(pen: Pen, { height, scale, width }: Page, { drop, full, time }: Reading, { scale: sc, threshold }: Params) {
    const drive = clamp((full - threshold) * 4, 0, 1);
    const step = (Math.min(width, height) / 6) / sc;
    const cx = width / 2;
    const cy = height / 2;
    const R = Math.hypot(width, height) / 2;
    const alpha = 0.12 + 0.88 * drive;
    const color: Color = [42 / 255, 161 / 255, 152 / 255, alpha];
    const dirs: [number, number][] = [
      [0, 1],
      [Math.cos(Math.PI / 3), Math.sin(Math.PI / 3)],
      [Math.cos((2 * Math.PI) / 3), Math.sin((2 * Math.PI) / 3)],
    ];
    for (const [dx, dy] of dirs) {
      const nx = -dy;
      const ny = dx;
      for (let k = -60; k <= 60; k++) {
        const off = k * step + Math.sin(time * 1.2 + k) * step * 0.1 * drive;
        const px = cx + nx * off;
        const py = cy + ny * off;
        pen.line(px - dx * R, py - dy * R, px + dx * R, py + dy * R, scale, color);
      }
    }
    if (drive > 0.5) {
      for (let i = 0; i < 3; i++) for (let j = -6; j <= 6; j++) {
        const ux = dirs[i][0] * j * step * Math.sqrt(3);
        const uy = dirs[i][1] * j * step * Math.sqrt(3);
        const nx = cx + ux;
        const ny = cy + uy;
        pen.rect(nx, ny, Math.max(1, step * 0.08), Math.max(1, step * 0.08), [42 / 255, 161 / 255, 152 / 255, drive - 0.4]);
      }
    }
    if (drop) pen.line(0, 0, width, height, 3 * scale, [42 / 255, 161 / 255, 152 / 255, 0.8]);
  }
}

// ---------------------------------------------------------------------------
// Strip: the world of less as a frame strip — a sine sharpened, folded, then
// carved level by level, in crosshatch.
// ---------------------------------------------------------------------------

export class Strip implements Sketch {
  readonly id = "strip";
  readonly name = "Strip";
  readonly params: Param[] = [
    { id: "density", label: "Density", max: 2, min: 0.2, step: 0.05, value: 1 },
  ];

  private depth = 0;

  draw(pen: Pen, { height, scale, width }: Page, { drop, high, low }: Reading, { density }: Params) {
    if (drop) this.depth = (this.depth + 1) % 4;
    const cols = 3;
    const rows = 2;
    const S = Math.min(width / cols, height / rows);
    const x0 = (width - cols * S) / 2;
    const y0 = (height - rows * S) / 2;
    const a = S * 0.12;
    const b = S * 0.88;
    const midY = S * 0.5;
    const amp = S * 0.3 * (0.8 + 0.2 * low);
    const sharp = Math.round(this.depth * 13 + high * 3);
    const A: Color = [1, 1, 1, 0.9];
    for (let p = 0; p < 6; p++) {
      const col = p % cols;
      const row = Math.floor(p / cols);
      const px = x0 + col * S;
      const py = y0 + row * S;
      loop(pen, [[px, py], [px + S, py], [px + S, py + S], [px, py + S]], scale, [1, 1, 1, 0.2]);
      if (p === 0) {
        for (let i = 0; i < 60; i++) {
          const u0 = i / 60;
          const u1 = (i + 1) / 60;
          pen.line(px + a + u0 * (b - a), py + midY - amp * Math.sin(u0 * TAU), px + a + u1 * (b - a), py + midY - amp * Math.sin(u1 * TAU), scale, A);
        }
      } else if (p === 1) {
        for (let i = 0; i < 60; i++) {
          const u0 = i / 60;
          const u1 = (i + 1) / 60;
          pen.line(px + a + u0 * (b - a), py + midY - amp * this.wave(u0, sharp), px + a + u1 * (b - a), py + midY - amp * this.wave(u1, sharp), scale, A);
        }
      } else if (p === 2) {
        loop(pen, [[px + a, py + midY], [px + a + (b - a) / 4, py + midY - amp], [px + a + (b - a) / 2, py + midY], [px + a + (3 * (b - a)) / 4, py + midY + amp], [px + b, py + midY]], scale, A);
      } else {
        const level = this.depth >= p - 2 ? [1, 3, 5][p - 3] : 0;
        this.gasket(pen, [[px + a, py + b], [px + S / 2, py + a], [px + b, py + b]], level, scale, A);
      }
      this.hatch(pen, px, py, S, density, p);
    }
  }

  private wave(u: number, n: number) {
    if (n === 0) return Math.sin(TAU * u);
    let s = 0;
    for (let k = 0; k < n; k++) {
      const m = 2 * k + 1;
      s += (k % 2 ? -1 : 1) * Math.sin(TAU * m * u) / (m * m);
    }
    return (s * 8) / (Math.PI * Math.PI);
  }

  private gasket(pen: Pen, tri: [number, number][], level: number, scale: number, color: Color) {
    const carve = (t: [number, number][], l: number) => {
      if (l === 0) {
        loop(pen, t, scale, color);
        return;
      }
      const [a, b, c] = t;
      const ab: [number, number] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      const bc: [number, number] = [(b[0] + c[0]) / 2, (b[1] + c[1]) / 2];
      const ca: [number, number] = [(c[0] + a[0]) / 2, (c[1] + a[1]) / 2];
      carve([a, ab, ca], l - 1);
      carve([ab, b, bc], l - 1);
      carve([ca, bc, c], l - 1);
    };
    carve(tri, level);
  }

  private hatch(pen: Pen, px: number, py: number, S: number, density: number, p: number) {
    const sp = (S / 14) / density;
    for (let d = -S; d < 2 * S; d += sp) {
      pen.line(px + d, py, px + d + S, py + S, 1, [1, 1, 1, 0.05 + (p % 3) * 0.02]);
    }
  }
}
