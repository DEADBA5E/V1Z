import type { Param, Params } from "../layers";
import { type Color, type Pen } from "../deadsh0w/pen";
import { mulberry } from "../deadsh0w/random";
import type { Reading } from "../deadsh0w/signal";
import type { Page, Sketch } from "../deadsh0w/sketches";

const G = 128;
const G1 = G + 1;
const M = 24;
const Q = 150;
const GREF = 30;
const HOP = 1;
const FLOOR = 0.2;
const RATE = 60;
const GRAINS = 12000;
const MAX_G = 40;
const CHORD_G = 12;
const ROOT = 440;
const DEGREES = [0, 7, 12, 15, 19, 5];
const SAND: Color = [226 / 255, 218 / 255, 202 / 255, 0.9];
const STRIKE: Color = [1, 1, 1, 1];
const FRAME: Color = [226 / 255, 218 / 255, 202 / 255, 0.2];

const STIFFNESS = (0.001 / (0.32 * 0.32)) * Math.sqrt(69e9 / (12 * 2700 * (1 - 0.33 * 0.33)));
const AXIS = Array.from({ length: M }, (_, m) => (x: number) => (m === 0 ? 1 : Math.SQRT2 * Math.cos(m * Math.PI * x)));
const OMEGA = new Float64Array(M * M);
for (let m = 0; m < M; m++) for (let n = 0; n < M; n++) OMEGA[m * M + n] = (Math.PI / 2) * (m * m + n * n);
const BASIS = new Float32Array(M * G1);
for (let m = 0; m < M; m++) for (let i = 0; i < G1; i++) BASIS[m * G1 + i] = AXIS[m](i / G);

const DIRS = 1024;
const DCOS = new Float32Array(DIRS);
const DSIN = new Float32Array(DIRS);
for (let i = 0; i < DIRS; i++) {
  DCOS[i] = Math.cos((2 * Math.PI * i) / DIRS);
  DSIN[i] = Math.sin((2 * Math.PI * i) / DIRS);
}

interface Field {
  f: number;
  im: Float32Array;
  peak: number;
  re: Float32Array;
}

const FIELDS = new Map<number, Field>();

function resonance(f: number, fk: number): [number, number] {
  const a = fk * fk - f * f;
  const b = (f * fk) / Q;
  const d = a * a + b * b;
  return [(f * f * a) / d, (-f * f * b) / d];
}

function field(f: number): Field {
  const q = Math.round(96 * Math.log2(f / ROOT));
  const cached = FIELDS.get(q);
  if (cached) return cached;
  if (FIELDS.size >= 64) FIELDS.delete(FIELDS.keys().next().value!);
  const freq = ROOT * 2 ** (q / 96);
  const x0 = 0.5;
  const y0 = 0.5;
  const bre = new Float32Array(M * G1);
  const bim = new Float32Array(M * G1);
  for (let m = 0; m < M; m++) {
    const ax = AXIS[m](x0);
    if (Math.abs(ax) < 1e-12) continue;
    const mo = m * G1;
    for (let n = 0; n < M; n++) {
      const w = ax * AXIS[n](y0);
      if (Math.abs(w) < 1e-12) continue;
      const [hr, hi] = resonance(freq, STIFFNESS * OMEGA[m * M + n]);
      const wr = w * hr;
      const wi = w * hi;
      const no = n * G1;
      for (let j = 0; j < G1; j++) {
        const b = BASIS[no + j];
        bre[mo + j] += wr * b;
        bim[mo + j] += wi * b;
      }
    }
  }
  const re = new Float32Array(G1 * G1);
  const im = new Float32Array(G1 * G1);
  const tr = new Float32Array(G1);
  const ti = new Float32Array(G1);
  let peak = 0;
  for (let j = 0; j < G1; j++) {
    tr.fill(0);
    ti.fill(0);
    for (let m = 0; m < M; m++) {
      const br = bre[m * G1 + j];
      const bi = bim[m * G1 + j];
      if (br === 0 && bi === 0) continue;
      const mo = m * G1;
      for (let i = 0; i < G1; i++) {
        const b = BASIS[mo + i];
        tr[i] += br * b;
        ti[i] += bi * b;
      }
    }
    const o = j * G1;
    for (let i = 0; i < G1; i++) {
      re[o + i] = tr[i];
      im[o + i] = ti[i];
      const a = Math.hypot(tr[i], ti[i]);
      if (a > peak) peak = a;
    }
  }
  const out = { f: freq, re, im, peak };
  FIELDS.set(q, out);
  return out;
}

function reach(f: number) {
  return 1 / Math.sqrt((2 * Math.PI * f) / STIFFNESS);
}

export class SandPlate implements Sketch {
  readonly id = "sandplate";
  readonly name = "SandPlate";
  readonly params: Param[] = [
    { id: "slice", label: "Slice", max: 2, min: 0.5, step: 0.01, value: 1 },
    { id: "drive", label: "Drive", max: 2, min: 0, step: 0.05, value: 1 },
    { id: "chord", label: "Chord", max: 2, min: 0, step: 0.05, value: 1 },
    { id: "grain", label: "Grain", max: 3, min: 0.5, step: 0.1, value: 1.4 },
  ];

  private owed = 0;
  private seed: number;
  private section = 0;
  private readonly x = new Float32Array(GRAINS);
  private readonly y = new Float32Array(GRAINS);

  constructor(seed = 0x9e3779b9) {
    this.seed = (seed >>> 0) || 0x9e3779b9;
    this.scatter();
  }

  draw(pen: Pen, { height, scale, width }: Page, { dt, drop, full, high, low }: Reading, params: Params) {
    const slice = params.slice ?? 1;
    const drive = params.drive ?? 1;
    const chord = params.chord ?? 1;
    const grain = params.grain ?? 1.4;

    if (drop) {
      this.section = (this.section + 1) % DEGREES.length;
      this.scatter();
    }

    const f = ROOT * 2 ** (DEGREES[this.section] / 12) * slice;
    const peak = MAX_G * Math.max(low, 0.6 * full) ** 2 * drive;
    const f2 = f * 1.5;
    const peak2 = CHORD_G * high * high * chord;

    const live: { F: Field; hop: number; scale: number }[] = [];
    if (peak > 1) {
      const F = field(f);
      live.push({ F, hop: HOP * reach(F.f), scale: peak / F.peak });
    }
    if (peak2 > 1) {
      const F = field(f2);
      live.push({ F, hop: HOP * reach(F.f), scale: peak2 / F.peak });
    }

    let want = this.owed + Math.min(Math.max(dt, 0), 0.1) * RATE;
    const steps = Math.floor(want + 1e-6);
    this.owed = Math.max(0, want - steps);
    for (let s = 0; s < steps; s++) for (const L of live) this.step(L.F, L.hop, L.scale);

    const side = Math.min(width, height) * 0.88;
    const x0 = (width - side) / 2;
    const y0 = (height - side) / 2;
    pen.line(x0, y0, x0 + side, y0, scale, FRAME);
    pen.line(x0 + side, y0, x0 + side, y0 + side, scale, FRAME);
    pen.line(x0 + side, y0 + side, x0, y0 + side, scale, FRAME);
    pen.line(x0, y0 + side, x0, y0, scale, FRAME);

    const color = drop ? STRIKE : SAND;
    const dot = 1.6 * grain * scale;
    for (let i = 0; i < GRAINS; i++) {
      pen.rect(x0 + this.x[i] * side - dot / 2, y0 + this.y[i] * side - dot / 2, dot, dot, color);
    }
  }

  private scatter() {
    const next = mulberry(this.seed);
    for (let i = 0; i < GRAINS; i++) {
      this.x[i] = next();
      this.y[i] = next();
    }
    this.seed = (next() * 2 ** 32) >>> 0 || 0x9e3779b9;
  }

  private step(F: Field, hop: number, scale: number) {
    let s = this.seed;
    const lo = FLOOR;
    const rise = (1 - lo) / GREF;
    const re = F.re;
    const im = F.im;
    const xs = this.x;
    const ys = this.y;
    for (let p = 0; p < GRAINS; p++) {
      let x = xs[p];
      let y = ys[p];
      const gx = x * G;
      const gy = y * G;
      let i = gx | 0;
      let j = gy | 0;
      if (i >= G) i = G - 1;
      if (j >= G) j = G - 1;
      const fx = gx - i;
      const fy = gy - j;
      const o = j * G1 + i;
      let a = re[o] + fx * (re[o + 1] - re[o]);
      let b = re[o + G1] + fx * (re[o + G1 + 1] - re[o + G1]);
      let c = im[o] + fx * (im[o + 1] - im[o]);
      let d = im[o + G1] + fx * (im[o + G1 + 1] - im[o + G1]);
      a += fy * (b - a);
      c += fy * (d - c);
      let amp = Math.sqrt(a * a + c * c) * scale;
      if (amp <= 1) continue;
      s ^= s << 13;
      s >>>= 0;
      s ^= s >>> 17;
      s ^= s << 5;
      s >>>= 0;
      if (amp > GREF) amp = GREF;
      const step = hop * (lo + rise * amp) * (0.5 + ((s >>> 10) & 1023) / 1023);
      const di = s >>> 22;
      x += step * DCOS[di];
      y += step * DSIN[di];
      if (x < 0) x = -x;
      else if (x > 1) x = 2 - x;
      if (y < 0) y = -y;
      else if (y > 1) y = 2 - y;
      if (x < 0 || x > 1) x = 0.5;
      if (y < 0 || y > 1) y = 0.5;
      xs[p] = x;
      ys[p] = y;
    }
    this.seed = s;
  }
}
