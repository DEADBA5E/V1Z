import { expect, test } from "vitest";
import { Bag } from "./bag";

test("every cut plays before one repeats", () => {
  const bag = new Bag(["a", "b", "c"], () => 0.5);
  const round = [bag.deal(""), bag.deal(""), bag.deal("")];
  expect([...round].sort()).toEqual(["a", "b", "c"]);
  expect(bag.deal(round[2]!)).not.toBe(round[2]);
});

test("a retired cut stays out until it is picked", () => {
  const bag = new Bag(["a", "b"]);
  bag.retire("a");
  expect([bag.deal("b"), bag.deal("b")]).toEqual(["b", "b"]);
  expect(bag.pick("a")).toBe(true);
  expect(bag.deal("b")).toBe("a");
});

test("nothing to deal once all are retired", () => {
  const bag = new Bag(["a"]);
  bag.retire("a");
  expect([bag.deal(""), bag.pick("gone")]).toEqual([undefined, false]);
});
