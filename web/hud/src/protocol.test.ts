import { readFileSync } from "node:fs";
import { decode } from "@msgpack/msgpack";
import { expect, test } from "vitest";
import type { ServerMessage } from "./gen/protocol";
import { HudMode, Level } from "./gen/protocol";
import { decodeMessage, spectrum, waveform } from "./socket";

const fixture = decode(readFileSync(new URL("./gen/fixture.msgpack", import.meta.url))) as ServerMessage[];

test("decodes every message the Rust server encodes", () => {
  const [hello, state, patch, log, tele] = fixture;
  expect(hello).toEqual({ type: "hello", data: { version: 1 } });
  expect(state.type === "state" && state.data.mode).toBe(HudMode.Compact);
  expect(state.type === "state" && state.data.presets).toBe(12);
  expect(patch).toEqual({ type: "patch", data: { preset: "x", auto_switch: true } });
  expect(log.type === "log" && log.data.level).toBe(Level.Warn);
  if (tele.type !== "telemetry") throw new Error(tele.type);
  expect(tele.data.seq).toBe(42);
  expect(tele.data.fps).toBeCloseTo(59.5);
  expect(Array.from(waveform(tele.data))).toEqual([-128, -1, 0, 1, 127]);
  expect(Array.from(spectrum(tele.data))).toEqual([0, 128, 255]);
});

test("decodes JSON debug frames", () => {
  expect(decodeMessage('{"type":"hello","data":{"version":1}}')).toEqual({ type: "hello", data: { version: 1 } });
});
