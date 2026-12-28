import { expect, test } from "vitest";
import { cardsOf } from "./track";
import type { State } from "./gen/protocol";

const state = (over: object) => ({ preset: "", scene: "", engine: "MilkDrop", now: { title: "", artist: "", art: "" }, ...over }) as State;

test("a card for the track, then one for the preset", () => {
  expect(cardsOf(state({ preset: "Fractal/Core/Benjam - Timepiece.milk", now: { title: "Yummy", artist: "Lurch", art: "abc" } }))).toEqual([
    { image: "/art/now/abc", above: "Lurch", below: "Yummy" },
    { image: "/library/thumbs/Fractal/Core/Benjam%20-%20Timepiece.jpg", above: "Fractal · Core", below: "Benjam - Timepiece" },
  ]);
});

test("no card without a track, and no image for a scene", () => {
  expect(cardsOf(state({ scene: "plasma" }))).toEqual([{ image: "", above: "MilkDrop", below: "plasma" }]);
});

test("a card for the cut while it shows", () => {
  const cut = { preset: "Benjam - Timepiece.milk", cut: "14-e8" };
  expect(cardsOf(state({ ...cut, cut_opacity: 0.8 })).at(-1)).toEqual({ image: expect.stringContaining("14-e8"), above: "Cut", below: "e8" });
  expect(cardsOf(state({ ...cut, cut_opacity: 0 }))).toHaveLength(1);
});
