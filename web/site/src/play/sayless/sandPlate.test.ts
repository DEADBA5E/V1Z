import { describe, expect, it } from "vitest";
import type { Params } from "../layers";
import { Pen, STRIDE } from "../deadsh0w/pen";
import type { Reading } from "../deadsh0w/signal";
import { SandPlate } from "./sandPlate";

const PAGE = { height: 540, scale: 1, width: 960 };
const QUIET: Reading = { breakdown: false, drop: false, dt: 1 / 60, follow: 0, full: 0, high: 0, kick: false, low: 0, snare: false, time: 0 };
const defaults = (s: SandPlate): Params => Object.fromEntries(s.params.map((p) => [p.id, p.value]));

function draw(sketch: SandPlate, reading: Partial<Reading> = {}, params: Params = {}) {
  const pen = new Pen();
  sketch.draw(pen, PAGE, { ...QUIET, ...reading }, { ...defaults(sketch), ...params });
  return Array.from({ length: pen.count }, (_, i) => pen.data.slice(i * STRIDE, (i + 1) * STRIDE));
}

describe("SandPlate", () => {
  it("draws finite strokes at every param extreme", () => {
    for (const end of ["min", "max"] as const) {
      const sketch = new SandPlate(1);
      const strokes = draw(
        sketch,
        { drop: true, follow: 1, full: 1, high: 1, low: 1 },
        Object.fromEntries(sketch.params.map((p) => [p.id, p[end]])),
      );
      expect(strokes.length).toBeGreaterThan(0);
      expect(strokes.every((s) => s.every(Number.isFinite))).toBe(true);
    }
  });

  it("moves grains toward the still lines and keeps them on the plate", () => {
    const sketch = new SandPlate(1);
    const before = draw(sketch, { full: 1, low: 1, dt: 1 / 60 });
    let after = before;
    for (let i = 0; i < 30; i++) after = draw(sketch, { full: 1, low: 1, dt: 1 / 60 });
    expect(after.length).toBe(before.length);
    const moved = after.filter((s, i) => s[0] !== before[i][0] || s[1] !== before[i][1]).length;
    expect(moved).toBeGreaterThan(0);
    for (const [, y1, , y2] of after.slice(4)) {
      expect(y1).toBeGreaterThanOrEqual(0);
      expect(y1).toBeLessThanOrEqual(540);
      expect(y2).toBeGreaterThanOrEqual(0);
      expect(y2).toBeLessThanOrEqual(540);
    }
  });

  it("scatters the sand on a drop", () => {
    const sketch = new SandPlate(1);
    draw(sketch, { full: 1, low: 1 });
    const before = draw(sketch, { full: 1, low: 1 });
    const struck = draw(sketch, { drop: true, full: 1, low: 1 });
    expect(struck.some((s, i) => s[0] !== before[i][0] || s[1] !== before[i][1])).toBe(true);
  });
});
