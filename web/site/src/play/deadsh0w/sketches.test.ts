import { describe, expect, it } from "vitest";
import type { Params } from "../layers";
import { hsla, Pen, STRIDE } from "./pen";
import type { Reading } from "./signal";
import { E8, Landscape, Loom, Sand, type Sketch, Wave } from "./sketches";

const PAGE = { height: 540, scale: 1, width: 960 };
const QUIET: Reading = { breakdown: false, drop: false, dt: 1 / 60, follow: 0, full: 0, high: 0, kick: false, low: 0, snare: false, time: 5 };

const defaults = (s: Sketch): Params => Object.fromEntries(s.params.map((p) => [p.id, p.value]));

function draw(sketch: Sketch, reading: Partial<Reading> = {}, params: Params = {}) {
  const pen = new Pen();
  sketch.draw(pen, PAGE, { ...QUIET, ...reading }, { ...defaults(sketch), ...params });
  return Array.from({ length: pen.count }, (_, i) => pen.data.slice(i * STRIDE, (i + 1) * STRIDE));
}

const heights = (strokes: Float32Array[]) => strokes.map((s) => s[3] - s[1]);

describe("sketches", () => {
  it.each([() => new Loom(), () => new Sand(1), () => new Wave(), () => new Landscape(1), () => new E8(1)])("draws finite strokes at every param extreme", (make) => {
    for (const end of ["min", "max"] as const) {
      const sketch = make();
      const strokes = draw(sketch, { follow: 1, full: 1 }, Object.fromEntries(sketch.params.map((p) => [p.id, p[end]])));
      expect(strokes.length).toBeGreaterThan(0);
      expect(strokes.every((s) => s.every(Number.isFinite))).toBe(true);
    }
  });

  it("weaves every thread of the loom", () => {
    expect(draw(new Loom())).toHaveLength((17 + 15) * 64);
  });

  it("loosens the loom with the bass", () => {
    const sway = (follow: number) => Math.max(...draw(new Loom(), { follow }).slice(0, 64).map((s) => Math.abs(s[0])));
    expect(sway(1)).toBeGreaterThan(sway(0) * 2);
  });

  it("scrolls the sound through the wave from the right", () => {
    const wave = new Wave();
    draw(wave, { dt: 2, full: 0 });
    const bars = heights(draw(wave, { dt: 0.5, full: 1 }));
    expect(bars[0]).toBeCloseTo(540 * 0.25);
    expect(bars[63]).toBeCloseTo(540 * (0.25 + 0.75 * 0.7));
  });

  it("keeps the sand on the page", () => {
    const sand = new Sand(1);
    for (let i = 0; i < 50; i++) for (const [x, y] of draw(sand, { dt: 3 }, { grain: 1 })) expect(x >= 0 && x <= 962 && y >= 0 && y <= 540).toBe(true);
  });

  it("links more of the e8 with the bass", () => {
    expect(draw(new E8(1), { follow: 1 }).length).toBeGreaterThan(draw(new E8(1)).length);
  });
});

describe("hsla", () => {
  it.each([
    [0, [1, 0, 0]],
    [120, [0, 1, 0]],
    [600, [0, 0, 1]],
  ])("turns hue %d into rgb", (h, rgb) => {
    hsla(h, 1, 0.5, 1).slice(0, 3).forEach((c, i) => expect(c).toBeCloseTo(rgb[i]));
  });
});
