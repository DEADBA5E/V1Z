export type Color = readonly [r: number, g: number, b: number, a: number];

export const STRIDE = 9;

export class Pen {
  count = 0;
  data = new Float32Array(1024 * STRIDE);

  clear() {
    this.count = 0;
  }

  line(x0: number, y0: number, x1: number, y1: number, width: number, [r, g, b, a]: Color) {
    let at = this.count++ * STRIDE;
    if (at + STRIDE > this.data.length) {
      const grown = new Float32Array(this.data.length * 2);
      grown.set(this.data);
      this.data = grown;
    }
    const d = this.data;
    d[at++] = x0;
    d[at++] = y0;
    d[at++] = x1;
    d[at++] = y1;
    d[at++] = width;
    d[at++] = r;
    d[at++] = g;
    d[at++] = b;
    d[at] = a;
  }

  rect(x: number, y: number, w: number, h: number, color: Color) {
    this.line(x + w / 2, y, x + w / 2, y + h, w, color);
  }
}

export function hsla(h: number, s: number, l: number, a: number): Color {
  const channel = (n: number) => {
    const k = (n + h / 30) % 12;
    return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1));
  };
  return [channel(0), channel(8), channel(4), a];
}
