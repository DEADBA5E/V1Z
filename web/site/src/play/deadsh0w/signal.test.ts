import { describe, expect, it } from "vitest";
import { Signal } from "./signal";

const DT = 1 / 60;

function play(seconds: number, bands: (t: number) => { bass?: number; treb?: number }) {
  const signal = new Signal();
  return Array.from({ length: Math.round(seconds / DT) }, (_, i) => signal.read({ bass: 1, mid: 1, treb: 1, ...bands(i * DT), dt: DT, time: i * DT }));
}

describe("Signal", () => {
  const pulse = (t: number) => (t % 0.5 < 0.1 ? 2 : 0.5);

  it("hears one kick per beat", () => {
    expect(play(4, (t) => ({ bass: pulse(t) })).filter((r) => r.kick)).toHaveLength(8);
  });

  it("stays quiet on level bands", () => {
    expect(play(10, () => ({})).some((r) => r.kick || r.snare || r.drop)).toBe(false);
  });

  it("calls a kick after a long break a drop", () => {
    const drops = play(20, (t) => ({ bass: t < 4 || t > 12 ? pulse(t) : 0.4 })).filter((r) => r.drop);
    expect(drops).toHaveLength(1);
    expect(drops[0].time).toBeCloseTo(12, 0);
  });

  it("hears a snare only between kicks", () => {
    expect(play(2, (t) => ({ bass: 0.5, treb: pulse(t) })).filter((r) => r.snare)).toHaveLength(4);
    expect(play(2, (t) => ({ bass: pulse(t), treb: pulse(t) })).some((r) => r.snare)).toBe(false);
  });

  it("calls a sustained bass dropout a breakdown", () => {
    const readings = play(10, (t) => ({ bass: t < 2 ? 2 : t > 8 ? 2 : 0.1 }));
    const breaks = readings.filter((r) => r.breakdown);
    expect(breaks).toHaveLength(1);
    expect(breaks[0].time).toBeCloseTo(4, 0);
  });

  it("never breaks down over a quiet intro", () => {
    expect(play(6, () => ({ bass: 0.1 })).some((r) => r.breakdown)).toBe(false);
  });
});
