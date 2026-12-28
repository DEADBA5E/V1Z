import { describe, expect, it } from "vitest";
import type { CuePoint, Playhead } from "./gen/protocol";
import { clock, columnsOf, countdown, inkOn, positionAt } from "./track";

const cue = (beat: number, time: number, more: Partial<CuePoint> = {}): CuePoint => ({ beat, time, color: "", end: 0, hot: "", name: "", ...more });
const head = (more: Partial<Playhead> = {}): Playhead => ({ beat: 9, playing: true, position: 4_000, tempo: 1, ...more });

describe("track", () => {
  it("reads columns", () => expect([...columnsOf("AX8K")]).toEqual([1, 127, 10]));

  it("writes in a color that shows on the flag", () => expect(["#33ff00", "#00c4ff", "#4d00ff", "#ff0017"].map(inkOn)).toEqual(["#000", "#000", "#fff", "#fff"]));

  it("moves between beats at the deck's tempo, and stops when beats do", () => {
    expect(positionAt(head(), 250)).toBe(4_250);
    expect(positionAt(head({ tempo: 1.5 }), 200)).toBe(4_300);
    expect(positionAt(head(), 60_000)).toBe(5_000);
    expect(positionAt(head({ playing: false }), 250)).toBe(4_000);
  });

  it("counts down to the next cue", () => {
    const cues = [cue(9, 4_000, { name: "Intro" }), cue(10, 4_500, { hot: "A", name: "Drop" }), cue(33, 16_000, { hot: "B" })];
    expect(countdown(cues, head())).toBe("−1");
    expect(countdown(cues, head({ beat: 10 }))).toBe("−23");
    expect(countdown(cues, head({ beat: 40 }))).toBe("");
    expect(countdown([], head())).toBe("");
    expect(countdown([cue(0, 5_000)], head())).toBe("");
  });

  it("shows time in tenths", () => {
    expect(clock(83_456)).toBe("1:23.4");
    expect(clock(0)).toBe("0:00.0");
  });
});
