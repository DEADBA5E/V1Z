import type { Playhead } from "../gen/protocol";
import { describe, expect, it } from "vitest";
import { BeatClock, hear, momentAt, type Playing, readingOf } from "./reading";

const columns = (...bands: number[]) => btoa(String.fromCharCode(...bands));
const head = (h: Partial<Playhead>): Playhead => ({ beat: 0, playing: true, position: 0, tempo: 1, ...h });
const playing = (over: Partial<Playing> = {}): Playing => ({
  now: { album: "", art: "", artist: "", bpm: 120, key: "10A", player: 1, title: "Track" },
  playhead: head({}),
  waveform: { columns: columns(100, 0, 50, 0, 80, 50), cues: [{ beat: 9, color: "", end: 0, hot: "A", name: "", time: 4000 }], duration: 60 },
  ...over,
});

describe("readingOf", () => {
  it("lays beats and bars on the track's own tempo", () => {
    const r = readingOf(playing({ now: { ...playing().now, bpm: 126 }, playhead: head({ tempo: 1.05 }) }));
    expect(r.bpm).toBeCloseTo(120);
    expect(r.beats[8]).toBeCloseTo(4);
    expect(r.bars[2]).toBeCloseTo(4);
  });

  it("takes the bands from the waveform", () => {
    const { energy } = readingOf(playing());
    expect([energy.low[0], energy.mid[0]]).toEqual([1, 0]);
    expect([energy.low[50 * 20], energy.mid[50 * 20]]).toEqual([0, 1]);
  });

  it("turns cue points into drops, in order with the phrases", () => {
    const { moments } = readingOf(playing());
    expect(moments.slice(0, 3).map((m) => [m.kind, m.t])).toEqual([["phrase", 0], ["drop", 4], ["phrase", 16]]);
  });

  it("still has beats without a player", () => {
    const r = readingOf(playing({ now: { ...playing().now, bpm: 0, key: "" }, waveform: { columns: "", cues: [], duration: 0 } }));
    expect([r.bpm, r.key.camelot, r.energy.low[0]]).toEqual([120, "8A", 0.8]);
  });
});

describe("momentAt", () => {
  it("counts beats into the track and since the last drop", () => {
    const r = readingOf(playing());
    expect([momentAt(r, 2).beat, momentAt(r, 2).drop]).toEqual([4, Infinity]);
    expect([momentAt(r, 5).beat, momentAt(r, 5).drop]).toEqual([10, 2]);
  });
});

describe("hear", () => {
  const loud = { bass: 2, mid: 1, treb: 0 };

  it("follows the sound when there is no waveform", () => {
    const r = readingOf(playing({ waveform: { columns: "", cues: [], duration: 0 } }));
    hear(r, 10, loud);
    expect([r.energy.low[200], r.energy.mid[200], r.energy.high[200]]).toEqual([1, 0.5, 0]);
  });

  it("leaves a waveform's bands alone", () => {
    const r = readingOf(playing());
    const before = r.energy.low[200];
    hear(r, 10, loud);
    expect(r.energy.low[200]).toBe(before);
  });
});

describe("BeatClock", () => {
  it("runs through a beat and waits for the next one", () => {
    const clock = new BeatClock();
    expect(clock.at(head({ beat: 5 }), 120, 1000)).toBeCloseTo(2);
    expect(clock.at(head({ beat: 5 }), 120, 1250)).toBeCloseTo(2.25);
    expect(clock.at(head({ beat: 5 }), 120, 1700)).toBeCloseTo(2.5);
    expect(clock.at(head({ beat: 6 }), 120, 1710)).toBeCloseTo(2.5);
  });

  it("holds still while paused", () => {
    const clock = new BeatClock();
    clock.at(head({ beat: 5 }), 120, 1000);
    const at = clock.at(head({ beat: 5 }), 120, 1250);
    expect(clock.at(head({ beat: 5, playing: false }), 120, 9000)).toBe(at);
  });
});
