import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { HubSocket } from "@v1z/ui/socket";
import type { Action, ServerMessage } from "@v1z/ui/gen/protocol";

class FakeSocket {
  static OPEN = 1;
  static all: FakeSocket[] = [];
  binaryType = "";
  readyState = FakeSocket.OPEN;
  sent: unknown[] = [];
  onopen?: () => void;
  onclose?: (e: { code: number; reason: string }) => void;
  onmessage?: (e: { data: unknown }) => void;

  constructor(public url: string) {
    FakeSocket.all.push(this);
  }

  send(data: unknown) {
    this.sent.push(data);
  }
}

const codec = {
  encode: (a: Action) => new TextEncoder().encode(JSON.stringify(a)),
  decode: (data: ArrayBuffer | Uint8Array | string) => JSON.parse(String(data)) as ServerMessage,
};
const last = () => FakeSocket.all.at(-1)!;
const close = (code: number, reason = "") => last().onclose?.({ code, reason });

describe("HubSocket", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("WebSocket", FakeSocket);
    FakeSocket.all = [];
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it("says hello before subscribing", () => {
    new HubSocket("wss://x/relay/join/r", codec, { hello: '{"key":"k"}', subscribe: { rate: 30, points: 128 } });
    last().onopen?.();
    expect(last().sent[0]).toBe('{"key":"k"}');
    expect(JSON.parse(new TextDecoder().decode(last().sent[1] as Uint8Array))).toEqual({ action: "telemetry.subscribe", value: { rate: 30, points: 128 } });
  });

  it("stops on a wrong key or a full room", () => {
    for (const code of [4403, 4429]) {
      const s = new HubSocket("wss://x", codec);
      close(code, "wrong key");
      vi.advanceTimersByTime(10_000);
      expect(s.ended).toBe("wrong key");
    }
    expect(FakeSocket.all).toHaveLength(2);
  });

  it("waits a while for a missing room, but not through other drops", () => {
    const s = new HubSocket("wss://x", codec);
    close(4404, "no such room");
    for (let i = 0; i < 30; i++) {
      vi.advanceTimersByTime(3000);
      close(1006);
    }
    expect(s.ended).toBe("");
    vi.advanceTimersByTime(60_000);
    close(4404, "no such room");
    expect(s.ended).toBe("no such room");
  });

  it("forgets a missing room once the screen answers", () => {
    const s = new HubSocket("wss://x", codec);
    close(4404);
    vi.advanceTimersByTime(3000);
    last().onmessage?.({ data: JSON.stringify({ type: "patch", data: { preset: "a" } }) });
    vi.advanceTimersByTime(5 * 60_000);
    close(4404);
    expect(s.ended).toBe("");
    expect(s.state.preset).toBe("a");
  });
});
