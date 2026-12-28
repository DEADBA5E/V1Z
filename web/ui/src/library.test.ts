import { describe, expect, it } from "vitest";
import { buildLibrary, neighbor, trustedLibrary } from "./library";

describe("trustedLibrary", () => {
  const all = buildLibrary(["a/one", "a/two", "b/three"], ["tex.jpg"], "/lib");
  const cases: [string, string[], string[]][] = [
    ["keeps trusted presets", ["a/two", "b/three"], ["a/two", "b/three"]],
    ["ignores names outside the library", ["a/one", "c/missing"], ["a/one"]],
    ["no list keeps everything", [], ["a/one", "a/two", "b/three"]],
    ["no overlap keeps everything", ["c/missing"], ["a/one", "a/two", "b/three"]],
  ];
  for (const [name, trusted, want] of cases) {
    it(name, () => {
      const lib = trustedLibrary(all, trusted);
      expect(lib.presets).toEqual(want);
      expect(lib.textures).toEqual(["tex.jpg"]);
      expect(lib.base).toBe("/lib");
    });
  }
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
