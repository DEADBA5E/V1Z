import { describe, expect, it } from "vitest";
import { EMPTY, LocalController, effectIndex, parsePalettes, reduce } from "./controller";
import { type Action, ArtEffect } from "./gen/protocol";

const state = { ...EMPTY, palettes: [{ colors: [], name: "neon" }] };

describe("reduce", () => {
  const cases: [string, Action, ReturnType<typeof reduce>][] = [
    ["viz in range", { action: "viz.opacity", value: 0.4 }, { viz_opacity: 0.4 }],
    ["viz clamps high", { action: "viz.opacity", value: 3 }, { viz_opacity: 1 }],
    ["cuts", { action: "cut.opacity", value: 2 }, { cut_opacity: 1 }],
    ["warp clamps low", { action: "art.warp", value: -1 }, { art_warp: 0 }],
    ["grade", { action: "art.grade", value: 0.5 }, { art_grade: 0.5 }],
    ["known palette", { action: "art.palette", value: "neon" }, { art_palette: "neon" }],
    ["artwork palette", { action: "art.palette", value: "" }, { art_palette: "" }],
    ["unknown palette", { action: "art.palette", value: "bogus" }, undefined],
    ["effect", { action: "art.effect", value: ArtEffect.Vhs }, { art_effect: ArtEffect.Vhs }],
    ["unknown effect", { action: "art.effect", value: "glitch" as ArtEffect }, undefined],
    ["web", { action: "web.enabled", value: true }, { web: true }],
    ["presets are not state", { action: "preset.next" }, undefined],
  ];
  for (const [name, action, want] of cases) it(name, () => expect(reduce(state, action)).toEqual(want));
});

describe("effectIndex", () => {
  it("matches the renderer's numbering", () => expect([effectIndex(ArtEffect.Pixel), effectIndex(ArtEffect.Ascii)]).toEqual([4, 5]));
});

describe("parsePalettes", () => {
  const cases: [string, string[], ReturnType<typeof parsePalettes>][] = [
    ["wasm format", ["neon:#3a0a4f,#ff3d9a"], [{ colors: ["#3a0a4f", "#ff3d9a"], name: "neon" }]],
    ["no colors", ["mono"], [{ colors: [], name: "mono" }]],
    ["empty", [], []],
  ];
  for (const [name, entries, want] of cases) it(name, () => expect(parsePalettes(entries)).toEqual(want));
});

describe("LocalController", () => {
  it("notifies after updates and stops after unsubscribe", () => {
    const seen: number[] = [];
    const c = new LocalController({}, (action, c) => {
      const patch = reduce(c.state, action);
      if (patch) c.update(patch);
    });
    const off = c.subscribe(() => seen.push(c.state.viz_opacity));
    c.send({ action: "viz.opacity", value: 0.25 });
    off();
    c.send({ action: "viz.opacity", value: 0.5 });
    expect(seen).toEqual([0.25]);
    expect(c.state.viz_opacity).toBe(0.5);
  });
});
