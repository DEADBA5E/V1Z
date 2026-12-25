import { describe, expect, it } from "vitest";
import { Rotation, trackKey } from "./rotation";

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
    expect(r.due(s(502))).toBe(true);
    r.auto = false;
    expect(r.due(s(600), "c")).toBe(false);
    r.auto = true;
    expect(r.due(s(601), "c")).toBe(false);
  });
});

describe("trackKey", () => {
  it("is empty without a title or artist", () => {
    expect(trackKey({ artist: "", title: "" })).toBeUndefined();
    expect(trackKey({ artist: "A", title: "" })).toBe("A\u001f");
  });
});
