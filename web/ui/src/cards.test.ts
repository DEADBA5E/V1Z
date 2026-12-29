import { expect, test } from "vitest";
import { cardsOf, looksOf, tracksOf } from "./track";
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

const deck = (player: number, over: object = {}) => ({ player, title: `T${player}`, artist: `A${player}`, art: `h${player}`, playing: true, on_air: true, ...over });

test.each([
  ["every track on air, the followed one first", [deck(1), deck(2)], ["T2", "T1"]],
  ["not a deck cued in the headphones", [deck(1, { on_air: false }), deck(2)], ["T2"]],
  ["not a stopped deck", [deck(1), deck(2, { playing: false })], ["T1"]],
  ["every playing deck when none says it is on air", [deck(1, { on_air: false }), deck(2, { on_air: false })], ["T2", "T1"]],
  ["nothing when only a headphone cue is moving", [deck(1, { on_air: false }), deck(2, { playing: false })], []],
])("the ID cards show %s", (_, decks, titles) => {
  expect(tracksOf(state({ decks, focus: 2 })).map((c) => c.below)).toEqual(titles);
});

test("without decks, the ID card is the track that is playing", () => {
  const now = { title: "Yummy", artist: "Lurch", art: "abc" };
  expect(tracksOf(state({ decks: [], now }))).toEqual([{ image: "/art/now/abc", above: "Lurch", below: "Yummy" }]);
  expect(tracksOf(state({ decks: [] }))).toEqual([]);
  expect(looksOf(state({ scene: "plasma", now }))).toHaveLength(1);
});
