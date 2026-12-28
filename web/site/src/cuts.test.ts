import { existsSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { CUTS } from "./cuts";
import { visuals } from "./play/visuals";

describe("cuts", () => {
  it("can build every cut it lists", () => expect(Object.keys(visuals)).toEqual([...CUTS]));

  it.each(CUTS)("%s matches its layer and has a thumbnail", (name) => {
    const layer = visuals[name]();
    expect([layer.name, layer.id]).toEqual([name, name.toLowerCase()]);
    expect(existsSync(new URL(`../public/posters/cuts/thumbs/${name}.jpg`, import.meta.url))).toBe(true);
  });
});
