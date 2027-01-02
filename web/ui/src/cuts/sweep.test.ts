import { expect, it } from "vitest";
import type { Reading } from "./reading";
import { sweepOf } from "./sweep";

const BEATS = 64;
const HZ = 20;

const reading = (over: { cue?: number; live?: boolean; quiet?: [from: number, to: number] } = {}) => {
  const { cue, live = false, quiet = [0, 0] } = over;
  const low = Array.from({ length: BEATS * HZ }, (_, i) => (i / HZ >= quiet[0] && i / HZ < quiet[1] ? 0.05 : 0.6));
  return { bpm: 60, energy: { hz: HZ, low }, live, moments: cue === undefined ? [] : [{ bar: 1, kind: "drop", strength: 1, t: cue }] } as unknown as Reading;
};

const edges = (sweep: (time: number) => number, beat: number) => {
  let turns = 0;
  for (let i = 0; i < 200; i++) if (Math.sign(sweep(beat + (i + 0.5) / 200)) !== Math.sign(sweep(beat + (i + 1.5) / 200))) turns++;
  return turns;
};

it("crosses the screen once a beat, and reaches an edge on the beat", () => {
  const sweep = sweepOf(reading());
  expect([8, 8.5, 9, 10].map((b) => Math.round(sweep(b)) + 0)).toEqual([1, 0, -1, 1]);
});

it("whips for eight beats after a cue", () => {
  const sweep = sweepOf(reading({ cue: 16 }));
  expect([15, 16, 18, 19, 23, 24].map((b) => edges(sweep, b))).toEqual([1, 2, 2, 4, 4, 1]);
});

it("rests in the middle through a quiet part", () => {
  const sweep = sweepOf(reading({ quiet: [32, 48] }));
  expect([34, 40, 47.9].map((b) => Math.abs(sweep(b)))).toEqual([0, 0, 0]);
  expect(Math.abs(sweep(50))).toBeCloseTo(1);
  expect(Math.abs(sweepOf(reading({ live: true, quiet: [32, 48] }))(40))).toBeCloseTo(1);
});

it.each([[{}], [{ cue: 16 }], [{ cue: 16, quiet: [32, 48] as [number, number] }]])("never jumps with %o", (over) => {
  const sweep = sweepOf(reading(over));
  for (let t = 4; t < 60; t += 0.001) expect(Math.abs(sweep(t + 0.001) - sweep(t))).toBeLessThan(0.02);
});
