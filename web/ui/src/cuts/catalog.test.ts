import { expect, test } from "vitest";
import { CUT_NAMES, cutThumb, cutTitle } from "./catalog";

test("every cut has a picture", () => {
  expect(CUT_NAMES.length).toBeGreaterThan(0);
  expect(CUT_NAMES.filter((n) => !cutThumb(n))).toEqual([]);
});

test("a readable title for a numbered cut", () => {
  expect(["wol-r5-9-pascal-pyramid", "14-e8", "3d-bands"].map(cutTitle)).toEqual(["pascal pyramid", "e8", "3d bands"]);
});
