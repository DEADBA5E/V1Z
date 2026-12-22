import type { Cover } from "./covers";

const SIDE = 48;
const COLORS = 9;
const ROUNDS = 10;

type RGB = [number, number, number];

const dist = (a: RGB, b: RGB) => (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2;
const luma = (c: RGB) => 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];

export async function palette(c: Cover): Promise<string[]> {
  await document.fonts.ready;
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = SIDE;
  const g = canvas.getContext("2d", { willReadFrequently: true })!;
  c.draw(g, SIDE);
  const d = g.getImageData(0, 0, SIDE, SIDE).data;
  const px: RGB[] = [];
  for (let i = 0; i < d.length; i += 4) px.push([d[i], d[i + 1], d[i + 2]]);

  const centres: RGB[] = [px[0]];
  while (centres.length < COLORS) {
    let far = px[0];
    let best = -1;
    for (const p of px) {
      const m = Math.min(...centres.map((c) => dist(p, c)));
      if (m > best) [best, far] = [m, p];
    }
    centres.push([...far]);
  }
  for (let r = 0; r < ROUNDS; r++) {
    const sums = centres.map(() => [0, 0, 0, 0]);
    for (const p of px) {
      let k = 0;
      for (let j = 1; j < centres.length; j++) if (dist(p, centres[j]) < dist(p, centres[k])) k = j;
      sums[k][0] += p[0];
      sums[k][1] += p[1];
      sums[k][2] += p[2];
      sums[k][3]++;
    }
    sums.forEach((s, k) => {
      if (s[3]) centres[k] = [s[0] / s[3], s[1] / s[3], s[2] / s[3]];
    });
  }
  return centres.sort((a, b) => luma(a) - luma(b)).map((c) => `rgb(${c.map(Math.round).join(" ")})`);
}
