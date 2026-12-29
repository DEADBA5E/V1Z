import { expect, it } from "vitest";
import type { Frame } from "./cut";
import { pulse } from "./pulse";

const at = (beat: number, over: Partial<Frame> = {}) => ({ bass: 0, beat, drop: Infinity, time: beat / 2, ...over }) as Frame;

it("kicks once on each beat, with a snare at the end of a phrase", () => {
  const read = pulse();
  expect([15, 15.5, 16].map((b) => read(at(b))).map((b) => [b.kick, b.snare])).toEqual([[true, true], [false, false], [true, false]]);
});

it("drops once", () => {
  const read = pulse();
  expect([at(7.9), at(8, { drop: 0 }), at(8.1, { drop: 0.1 }), at(9, { drop: 1 })].map((f) => read(f).dropped)).toEqual([false, true, false, false]);
});

it("follows the bass up faster than down, and doesn't leap when the track jumps", () => {
  const read = pulse();
  read(at(0));
  const up = read(at(0.1, { bass: 1 })).follow;
  const down = up - read(at(0.2)).follow;
  expect(up).toBeGreaterThan(down);
  expect(read(at(400)).dt).toBe(0.1);
  expect(read(at(0)).dt).toBe(0);
});
