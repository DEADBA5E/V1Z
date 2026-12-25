import { describe, expect, it } from "vitest";
import { MissedRate } from "./telemetry";

describe("MissedRate", () => {
  it("counts misses over the last minute", () => {
    const r = new MissedRate();
    expect(r.push(0, 5)).toBe(0);
    expect(r.push(30_000, 7)).toBe(2);
    expect(r.push(61_000, 9)).toBe(2);
  });
});
