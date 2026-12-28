import { describe, expect, it } from "vitest";
import { Autopilot, Cues } from "./autopilot";
import { EMPTY } from "./controller";

const cues = [
  { beat: 1, name: "Intro", hot: "B" },
  { beat: 33, name: "Drop", hot: "B" },
  { beat: 65, hot: "B" },
];

function run(player: number, steps: [at: number, beat: number, playing: boolean][]) {
  const c = new Cues();
  return steps.flatMap(([at, beat, playing]) => {
    const decks = [1, 2].map((p) => ({ player: p, playing: p !== player || playing, master: p === 1, beat: p === player ? beat : 500, trackId: p, track: { cues } }));
    const label = c.observe(decks, 0, at * 1000);
    return label ? [[at, label]] : [];
  });
}

describe("Cues", () => {
  it.each<[string, number, [number, number, boolean][], [number, string][]]>([
    ["reached", 1, [[0, 31, true], [0.5, 32, true], [1, 33, true], [1.5, 34, true]], [[1, "Drop"]]],
    ["missed beats", 1, [[0, 31, true], [1.5, 34, true]], [[1.5, "Drop"]]],
    ["joined on a cue", 1, [[0, 33, true], [0.1, 33, true]], []],
    ["started from a cue", 1, [[0, 33, false], [5, 33, true]], [[5, "Drop"]]],
    ["started just after", 1, [[0, 33, false], [5, 34, true]], [[5, "Drop"]]],
    ["paused on a cue", 1, [[0, 32, true], [0.5, 33, false]], []],
    ["hot cue", 1, [[0, 10, true], [0.5, 65, true]], [[0.5, "B"]]],
    ["jumped past", 1, [[0, 10, true], [0.5, 40, true]], []],
    ["not the master", 2, [[0, 32, true], [0.5, 33, true]], []],
  ])("%s", (_, player, steps, want) => expect(run(player, steps)).toEqual(want));

  it("fires once for a loop on a cue", () => {
    const loop = Array.from({ length: 80 }, (_, i): [number, number, boolean] => [0.5 + i * 0.5, 33 + (i % 4), true]);
    expect(run(1, [[0, 32, true], ...loop])).toEqual([[0.5, "Drop"]]);
    expect(run(1, [[0, 32, true], ...loop, [60, 32, true], [60.5, 33, true]])).toHaveLength(2);
  });
});

describe("Autopilot", () => {
  const start = { ...EMPTY, art: true, art_image: "cover", viz_opacity: 0.9, art_opacity: 0.7, art_warp: 0.2, auto_switch: true };

  it("gives the faders back unless they were moved", () => {
    const a = new Autopilot();
    let s = { ...start, ...a.set(true, start) };
    expect(s).toEqual({ ...start, autopilot: true });
    s = { ...s, ...a.mix(s) };
    expect(s.viz_opacity).not.toBe(start.viz_opacity);
    expect({ ...s, ...a.set(false, s) }).toEqual(start);
    s = { ...start, ...a.set(true, start) };
    s = { ...s, ...a.mix(s), art_warp: 0.55 };
    expect({ ...s, ...a.set(false, s) }).toEqual({ ...start, art_warp: 0.55 });
  });

  it("holds a held preset again", () => {
    const a = new Autopilot();
    const held = { ...start, auto_switch: false };
    const on = { ...held, ...a.set(true, held) };
    expect(on.auto_switch).toBe(true);
    expect({ ...on, ...a.set(false, on) }).toEqual({ ...held, autopilot: false });
  });

  it("keeps the visuals bright without artwork", () => {
    const a = new Autopilot();
    for (let i = 0; i < 6; i++) expect(a.mix({ ...start, art_image: "" }).viz_opacity).toBe(1);
  });
});
