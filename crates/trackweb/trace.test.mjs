import assert from "node:assert/strict";
import { test } from "node:test";
import { paletteOf, pictureCut, trace, tracedCut, workSize } from "./trace.js";

// what a browser has and node does not
globalThis.Path2D = class {};
globalThis.Image = class { decode() {} };
globalThis.document = { createElement: () => ({ getContext: () => ({ createImageData: () => ({}), drawImage() {}, getImageData: () => ({}) }) }) };

const image = (width, height, at) => {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let i = 0; i < width * height; i++) data.set(at(i % width, Math.floor(i / width)), i * 4);
  return { data, height, width };
};
const disc = image(64, 64, (x, y) => (Math.hypot(x - 32, y - 32) < 20 ? [240, 30, 90, 255] : [0, 0, 0, 0]));

test("flat art compiles to one layer of its own color", () => {
  const { layers } = trace(disc);
  assert.equal(layers.length, 1);
  assert.match(JSON.stringify(layers), /"rgb":\[240,30,90\]/);
});

test("both ways make a module that parses, with and without the show's colors", async () => {
  for (const follow of [false, true]) {
    for (const source of [tracedCut(trace(disc), follow), pictureCut("data:image/png;base64,AAAA", 64, 64, follow)]) {
      const cut = await import(`data:text/javascript,${encodeURIComponent(source)}`);
      assert.ok(cut.default);
    }
  }
});

test("a small accent keeps its color", () => {
  const dotted = image(64, 64, (x, y) => (Math.hypot(x - 48, y - 16) < 5 ? [20, 220, 60, 255] : [30, 30, 40, 255]));
  assert.match(JSON.stringify(trace(dotted).layers), /"rgb":\[20,220,60\]/);
});

test("a picture suggests four colors, and a big one is worked on small", () => {
  const four = paletteOf([[10, 10, 10], [200, 20, 20], [20, 200, 20], [240, 240, 240]]);
  assert.equal(four.length, 4);
  const [w, h] = Object.values(workSize(4000, 2000));
  assert.ok(w <= 1024 && Math.abs(w / h - 2) < 0.05);
});
