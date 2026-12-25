import { decode, encode } from "@msgpack/msgpack";
import { type Action, LocalController } from "@v1z/ui/controller";
import { Level } from "@v1z/ui/gen/protocol";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Remote } from "./remote";

class FakeSocket {
  static OPEN = 1;
  static all: FakeSocket[] = [];
  binaryType = "";
  readyState = FakeSocket.OPEN;
  sent: unknown[] = [];
  onopen?: () => void;
  onclose?: (e: { code: number }) => void;
  onmessage?: (e: { data: unknown }) => void;

  constructor(public url: string) {
    FakeSocket.all.push(this);
  }

  send(data: string | Uint8Array) {
    this.sent.push(typeof data === "string" ? data : decode(data));
  }

  hello(room = "r00m", key = "k3y") {
    this.onmessage?.({ data: JSON.stringify({ room, key, qr: "data:qr", url: `https://deadv1z.com/remote/#${room}.${key}` }) });
  }

  remotes(n: number, joined = true) {
    this.onmessage?.({ data: JSON.stringify({ joined, remotes: n }) });
  }
}

const last = () => FakeSocket.all.at(-1)!;

const display = () => {
  const actions: Action[] = [];
  const controller = new LocalController({ engine: "test" }, (a, c) => {
    actions.push(a);
    if (a.action === "preset.load") c.update({ preset: a.value });
  });
  const remote = new Remote(controller);
  remote.start();
  last().onopen?.();
  return { actions, controller, remote, socket: last() };
};

describe("Remote", () => {
  beforeEach(() => {
    const store = new Map<string, string>();
    vi.stubGlobal("WebSocket", FakeSocket);
    vi.stubGlobal("location", { protocol: "https:", host: "deadv1z.com" });
    vi.stubGlobal("sessionStorage", { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => store.set(k, v), removeItem: (k: string) => store.delete(k) });
    FakeSocket.all = [];
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it("opens a room and resumes it after a reload", () => {
    const { controller, remote, socket } = display();
    expect(socket.url).toBe("wss://deadv1z.com/relay/host");
    expect(socket.sent).toEqual(["{}"]);
    socket.hello();
    expect(remote.qr).toBe("data:qr");
    expect(controller.state.url).toBe("https://deadv1z.com/remote/#r00m.k3y");
    expect(Remote.saved).toBe(true);
    display();
    expect(JSON.parse(last().sent[0] as string)).toEqual({ room: "r00m", key: "k3y" });
  });

  it("sends phones the whole state when one joins, then only changes", () => {
    const { controller, socket } = display();
    socket.hello();
    controller.update({ preset: "a" });
    expect(socket.sent).toHaveLength(1);
    controller.log("audio", Level.Info, "hi");
    socket.remotes(1);
    const [state, logs] = socket.sent.slice(1) as { type: string; data: Record<string, unknown> }[];
    expect(state).toMatchObject({ type: "state", data: { engine: "test", preset: "a" } });
    expect(logs).toMatchObject({ type: "logs", data: [{ text: "hi" }] });
    socket.sent = [];
    controller.update({ preset: "b", engine: "test" });
    controller.log("audio", Level.Warn, "later");
    expect(socket.sent).toEqual([{ type: "patch", data: { preset: "b" } }, expect.objectContaining({ type: "log", data: expect.objectContaining({ text: "later" }) })]);
  });

  it("applies phone actions but not subscriptions", () => {
    const { actions, controller, socket } = display();
    socket.hello();
    const phone = (a: unknown) => socket.onmessage?.({ data: encode(a).slice().buffer });
    phone({ action: "telemetry.subscribe", value: { rate: 30, points: 128 } });
    phone({ action: "preset.load", value: "x" });
    socket.onmessage?.({ data: new Uint8Array([0xc1]).buffer });
    expect(actions).toEqual([{ action: "preset.load", value: "x" }]);
    expect(controller.state.preset).toBe("x");
  });

  it("opens a new room when another display takes this one", () => {
    vi.useFakeTimers();
    const { remote, socket } = display();
    socket.hello();
    socket.onclose?.({ code: 4409 });
    expect(Remote.saved).toBe(false);
    expect(remote.qr).toBe("");
    vi.runOnlyPendingTimers();
    last().onopen?.();
    expect(last()).not.toBe(socket);
    expect(last().sent).toEqual(["{}"]);
  });
});
