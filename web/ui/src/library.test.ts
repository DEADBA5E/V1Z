import { describe, expect, it } from "vitest";
import { buildLibrary, neighbor, thumbUrl, without } from "./library";

describe("without", () => {
  const all = buildLibrary(["a/one", "a/two", "b/three"], ["tex.jpg"], "/lib");
  const cases: [string, string[], string[]][] = [
    ["leaves out skipped presets", ["a/one"], ["a/two", "b/three"]],
    ["ignores names outside the library", ["a/two", "c/missing"], ["a/one", "b/three"]],
    ["no list keeps everything", [], ["a/one", "a/two", "b/three"]],
    ["everything skipped keeps everything", ["a/one", "a/two", "b/three"], ["a/one", "a/two", "b/three"]],
  ];
  for (const [name, skipped, want] of cases) {
    it(name, () => {
      const lib = without(all, skipped);
      expect(lib.presets).toEqual(want);
      expect(lib.textures).toEqual(["tex.jpg"]);
      expect(lib.base).toBe("/lib");
    });
  }
});

describe("thumbUrl", () => {
  it.each([
    ["a/one", "/library/thumbs/a/one.jpg"],
    ["native/bz", "/native/thumbs/bz.jpg"],
  ])("%s is at %s", (name, want) => expect(thumbUrl(name)).toBe(want));
});

describe("neighbor", () => {
  const list = ["a", "b", "c"];
  it.each([
    ["b", 1, "c"],
    ["c", 1, "a"],
    ["a", -1, "c"],
    ["gone", 1, "a"],
    ["gone", -1, "c"],
  ])("steps from %s by %d to %s", (from, by, to) => expect(neighbor(list, from, by)).toBe(to));
  it("has nowhere to go in an empty list", () => expect(neighbor([], "a", 1)).toBeUndefined());
});
