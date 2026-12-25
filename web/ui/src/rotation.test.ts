import { describe, expect, it } from "vitest";
import { Rotation } from "./rotation";

describe("Rotation", () => {
  it("follows tracks when now-playing is known and the timer otherwise", () => {
    const s = (n: number) => n * 1000;
    const r = new Rotation(30, 0);
    expect(r.due(s(10))).toBe(false);
    expect(r.due(s(31))).toBe(true);
    r.switched(s(31));
    expect(r.due(s(32), "a")).toBe(true);
    expect(r.due(s(500), "a")).toBe(false);
    expect(r.due(s(501), "b")).toBe(true);
    expect(r.due(s(502))).toBe(false);
    expect(r.due(s(531))).toBe(false);
    expect(r.due(s(533))).toBe(true);
    r.switched(s(533));
    expect(r.due(s(534), "d")).toBe(true);
    expect(r.due(s(535))).toBe(false);
    expect(r.due(s(536), "d")).toBe(false);
    r.auto = false;
    expect(r.due(s(600), "c")).toBe(false);
    r.auto = true;
    expect(r.due(s(601), "c")).toBe(false);
  });
});
