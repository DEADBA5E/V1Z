import { describe, expect, it } from "vitest";
import type { Params } from "../layers";
import { Pen, STRIDE } from "./pen";
import type { Reading } from "./signal";
import type { Sketch } from "./sketches";
import { Bands3D, BurnBorders, ChaosSine, Desk, Faraday, LevelOfDetail, Marbling, Orrery, Seismograph, Strip } from "./extra";

const PAGE = { height: 540, scale: 1, width: 960 };
const QUIET: Reading = { breakdown: false, drop: false, dt: 1 / 60, follow: 0, full: 0, high: 0, kick: false, low: 0, snare: false, time: 5 };
const LOUD: Reading = { ...QUIET, drop: true, dt: 30, follow: 1, full: 1, high: 1, kick: true, low: 1 };

const defaults = (s: Sketch): Params => Object.fromEntries(s.params.map((p) => [p.id, p.value]));

function draw(sketch: Sketch, reading: Partial<Reading> = {}, params: Params = {}) {
  const pen = new Pen();
  sketch.draw(pen, PAGE, { ...QUIET, ...reading }, { ...defaults(sketch), ...params });
  return Array.from({ length: pen.count }, (_, i) => pen.data.slice(i * STRIDE, (i + 1) * STRIDE));
}

describe("extra cuts", () => {
  const cuts: [string, () => Sketch][] = [
    ["BurnBorders", () => new BurnBorders()],
    ["Seismograph", () => new Seismograph()],
    ["Orrery", () => new Orrery()],
    ["Desk", () => new Desk()],
    ["Bands3D", () => new Bands3D()],
    ["LevelOfDetail", () => new LevelOfDetail()],
    ["ChaosSine", () => new ChaosSine()],
    ["Marbling", () => new Marbling()],
    ["Faraday", () => new Faraday()],
    ["Strip", () => new Strip()],
  ];

  it.each(cuts)("%s draws finite strokes at every param extreme", (_name, make) => {
    for (const end of ["min", "max"] as const) {
      const sketch = make();
      const strokes = draw(sketch, LOUD, Object.fromEntries(sketch.params.map((p) => [p.id, p[end]])));
      expect(strokes.length).toBeGreaterThan(0);
      expect(strokes.every((s) => s.every(Number.isFinite))).toBe(true);
    }
  });

  it("burns borders inland and redraws them on a drop", () => {
    const sketch = new BurnBorders();
    const whole = draw(sketch, { drop: true });
    const burnt = draw(sketch, { dt: 120 });
    expect(burnt.length).toBeGreaterThan(0);
    expect(burnt.length).toBeLessThan(whole.length);
    expect(draw(sketch, { drop: true }).length).toBe(whole.length);
  });

  it("freezes the burn through a breakdown", () => {
    const sketch = new BurnBorders();
    draw(sketch, { drop: true });
    const before = draw(sketch, { breakdown: true });
    const after = draw(sketch, { dt: 60 });
    expect(after.length).toBe(before.length);
  });

  it("adds ink on a kick and clears it on a drop", () => {
    const sketch = new Marbling();
    const base = draw(sketch);
    const kicked = draw(sketch, { kick: true });
    expect(kicked.length).toBeGreaterThan(base.length);
    expect(draw(sketch, { drop: true }).length).toBeLessThan(kicked.length);
  });

  it("pours more of the gasket over time", () => {
    const sketch = new ChaosSine();
    const sparse = draw(sketch, { dt: 0 });
    const full = draw(sketch, { dt: 60 });
    expect(full.length).toBeGreaterThan(sparse.length);
  });

  it("steps the sphere a level coarser on each drop", () => {
    const sketch = new LevelOfDetail();
    const full = draw(sketch);
    const coarse = draw(sketch, { drop: true });
    expect(coarse.length).not.toBe(full.length);
  });
});
