import { describe, expect, it } from "vitest";
import { buildLibrary, trustedLibrary } from "./library";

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
