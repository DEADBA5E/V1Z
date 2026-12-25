import { decode, encode } from "@msgpack/msgpack";
import type { Action, LocalController, LogLine, State, Telemetry } from "@v1z/ui";

const FRAME_MS = 1000 / 30;
const RETRY_MS = 2000;
const ROOM = "v1z-remote-room";
const LOCAL = new Set(["telemetry.subscribe", "audio.subscribe"]);
const MOVED = 4409;

interface Hello {
  key: string;
  qr?: string;
  room: string;
  url?: string;
}

export const relayUrl = (loc: Location = location) => `${loc.protocol === "https:" ? "wss:" : "ws:"}//${loc.host}/relay/host`;

export class Remote {
  remotes = 0;
  qr = "";
  url = "";
  onChange?: () => void;
  private ws?: WebSocket;
  private sent?: State;
  private logged = -1;
  private frame = 0;
  private started = false;

  constructor(
    private controller: LocalController,
    private outgoing: (s: State) => State = (s) => s,
  ) {}

  static get saved() {
    return sessionStorage.getItem(ROOM) !== null;
  }

  start() {
    if (this.started) return;
    this.started = true;
    this.controller.subscribe(() => this.sync());
    this.controller.telemetry((t) => this.telemetry(t));
    this.connect();
  }

  private connect() {
    const ws = new WebSocket(relayUrl());
    this.ws = ws;
    ws.binaryType = "arraybuffer";
    ws.onopen = () => ws.send(sessionStorage.getItem(ROOM) ?? "{}");
    ws.onclose = (e) => {
      if (this.ws !== ws) return;
      if (e.code === MOVED) {
        sessionStorage.removeItem(ROOM);
        this.qr = this.url = "";
      }
      this.remotes = 0;
      this.onChange?.();
      setTimeout(() => this.connect(), RETRY_MS);
    };
    ws.onmessage = (e) => (typeof e.data === "string" ? this.control(JSON.parse(e.data)) : this.action(e.data as ArrayBuffer));
  }

  private control(m: Partial<Hello> & { remotes?: number }) {
    if (m.room && m.key) {
      sessionStorage.setItem(ROOM, JSON.stringify({ room: m.room, key: m.key }));
      this.qr = m.qr ?? "";
      this.url = m.url ?? "";
      this.controller.update({ url: this.url });
    }
    if (m.remotes !== undefined) {
      const joined = m.remotes > this.remotes;
      this.remotes = m.remotes;
      if (joined) this.full();
    }
    this.onChange?.();
  }

  private action(data: ArrayBuffer) {
    let a: Action;
    try {
      a = decode(new Uint8Array(data)) as Action;
    } catch {
      return;
    }
    if (typeof a?.action !== "string" || LOCAL.has(a.action)) return;
    this.controller.send(a);
  }

  private post(m: unknown) {
    if (this.ws?.readyState === WebSocket.OPEN && this.remotes > 0) this.ws.send(encode(m));
  }

  private full() {
    const state = this.outgoing(this.controller.state as State);
    this.sent = state;
    this.post({ type: "state", data: state });
    const lines = this.controller.logs;
    this.logged = lines.at(-1)?.seq ?? -1;
    this.post({ type: "logs", data: lines });
  }

  private sync() {
    if (!this.remotes || !this.sent) return;
    const next = this.outgoing(this.controller.state as State);
    const patch: Partial<Record<keyof State, unknown>> = {};
    let changed = false;
    for (const k of Object.keys(next) as (keyof State)[]) {
      if (next[k] === this.sent[k] || JSON.stringify(next[k]) === JSON.stringify(this.sent[k])) continue;
      patch[k] = next[k];
      changed = true;
    }
    this.sent = next;
    if (changed) this.post({ type: "patch", data: patch });
    const fresh = this.controller.logs.filter((l: LogLine) => l.seq > this.logged);
    for (const line of fresh) this.post({ type: "log", data: line });
    if (fresh.length) this.logged = fresh.at(-1)!.seq;
  }

  private telemetry(t: Telemetry) {
    const now = performance.now();
    if (!this.remotes || now - this.frame < FRAME_MS) return;
    this.frame = now;
    this.post({ type: "telemetry", data: t });
  }
}
