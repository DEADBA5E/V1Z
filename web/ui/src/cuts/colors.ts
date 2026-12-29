export type Color = readonly [number, number, number];
export type Colors = readonly [Color, Color, Color];

const RECOLOR_MS = 2000;
const WARM: Color = [1, 0.55, 0.2];
const WHITE: Color = [1, 1, 1];

export const mix = (a: Color, b: Color, k: number): Color => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];

export const dim = ([r, g, b]: Color, k: number): Color => [r * k, g * k, b * k];

export const luma = ([r, g, b]: Color) => 0.2126 * r + 0.7152 * g + 0.0722 * b;

export function parse(hex: string): Color {
  const n = Number.parseInt(hex.slice(1), 16);
  return [(n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

export const hexOf = (c: Color) => `#${c.map((v) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, "0")).join("")}`;

export const colorsOf = ([a, b, c]: readonly string[]): Colors => {
  const first = a ? parse(a) : WARM;
  return [first, b ? parse(b) : first, c ? parse(c) : first];
};

export function pure(c: Color): Color {
  const [hi, lo] = [Math.max(...c), Math.min(...c)];
  return hi - lo < 0.02 ? WHITE : [(c[0] - lo) / (hi - lo), (c[1] - lo) / (hi - lo), (c[2] - lo) / (hi - lo)];
}

export function bright(c: Color, floor = 0.4): Color {
  const lit = dim(c, 1 / Math.max(...c, 0.01));
  const l = luma(lit);
  return l < floor ? mix(lit, WHITE, (floor - l) / (1 - l)) : lit;
}

export class ColorFade {
  private from: Colors;
  private key = "";
  private start = -Infinity;
  private to: Colors;

  constructor() {
    this.from = this.to = colorsOf([]);
  }

  at(wanted: readonly string[], now: number): Colors {
    const key = wanted.join();
    if (key !== this.key) {
      const first = !this.key;
      this.from = this.read(now);
      this.to = colorsOf(wanted);
      this.key = key;
      this.start = first ? -Infinity : now;
    }
    return this.read(now);
  }

  private read(now: number): Colors {
    const x = Math.min(1, (now - this.start) / RECOLOR_MS);
    if (x === 1) return this.to;
    const k = x * x * (3 - 2 * x);
    return [0, 1, 2].map((i) => mix(this.from[i], this.to[i], k)) as unknown as Colors;
  }
}
