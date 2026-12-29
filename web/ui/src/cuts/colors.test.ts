import { describe, expect, it } from "vitest";
import { bright, ColorFade, colorsOf, hexOf, luma, parse, pure } from "./colors";
import { repaint, themeOf } from "./theme";
import { along, rampOf } from "./tint";

const covers = { dark: ["#1a0505", "#02021c", "#1a0505"], gray: ["#ffffff", "#ff8c33", "#ffffff"], single: ["#ff8c33", "#ff8c33", "#ff8c33"], vivid: ["#3a7bd5", "#ff5e3a", "#c04bd8"] };

describe("colors", () => {
  it("reads and writes hex", () => {
    expect(hexOf(parse("#3a7bd5"))).toBe("#3a7bd5");
  });

  it("makes a laser color as saturated as it can be", () => {
    expect(pure(parse("#804020")).map((v) => +v.toFixed(2))).toEqual([1, 0.33, 0]);
    expect(pure([0.5, 0.5, 0.5])).toEqual([1, 1, 1]);
  });

  it("lifts a dark color until it shows", () => {
    expect(luma(bright(parse("#02021c")))).toBeCloseTo(0.4);
  });

  it("shows the first colors at once and fades to the next", () => {
    const fade = new ColorFade();
    expect(fade.at(["#ff0000"], 0)[0]).toEqual([1, 0, 0]);
    expect(fade.at(["#0000ff"], 5000)[0]).toEqual([1, 0, 0]);
    expect(fade.at(["#0000ff"], 6000)[0]).toEqual([0.5, 0, 0.5]);
    expect(fade.at(["#0000ff"], 7000)[0]).toEqual([0, 0, 1]);
  });
});

describe.each(Object.entries(covers))("a %s cover", (_, hex) => {
  const colors = colorsOf(hex);

  it("makes themes that read against their background", () => {
    for (let i = 0; i < 6; i++) {
      const { bg, fg, head, link } = themeOf(colors, i);
      for (const ink of [fg, head, link]) expect(luma(ink) - luma(bg)).toBeGreaterThan(0.2);
      expect(hexOf(head)).not.toBe(hexOf(link));
    }
  });

  it("tints from black to bright", () => {
    const ramp = rampOf(colors);
    expect(along(ramp, 0)).toEqual([0, 0, 0]);
    expect(luma(along(ramp, 1))).toBeGreaterThan(0.6);
  });
});

it("repaints a cut's themes in place, and gives back its own colors at grade 0", () => {
  const plain = { bg: "#002b36", dim: "#586e75", fg: "#93a1a1", head: "#b58900", link: "#2aa198" };
  const [themes, hues] = [[{ ...plain }], { magenta: "#d33682" }];
  const paint = repaint(themes, hues);
  paint(colorsOf(covers.vivid), 1);
  expect(themes[0].head).toBe(hexOf(themeOf(colorsOf(covers.vivid), 0).head));
  expect(hues.magenta).not.toBe("#d33682");
  paint(colorsOf(covers.vivid), 0);
  expect([themes[0], hues.magenta]).toEqual([plain, "#d33682"]);
});
