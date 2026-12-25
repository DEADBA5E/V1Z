import { decode, encode } from "@msgpack/msgpack";
import { type Controller, EMPTY, Listeners, MAX_LOGS } from "@v1z/ui/controller";
import type { Action, AudioWindow, LogLine, ServerMessage, State, Subscribe, Telemetry } from "@v1z/ui/gen/protocol";

export const PROTOCOL_VERSION = 1;
const RETRY_MS = 1000;

export function decodeMessage(data: ArrayBuffer | Uint8Array | string): ServerMessage {
  if (typeof data === "string") return JSON.parse(data) as ServerMessage;
  return decode(data instanceof Uint8Array ? data : new Uint8Array(data)) as ServerMessage;
}

export class HubSocket implements Controller {
  private current: State = { ...EMPTY };
  private lines: LogLine[] = [];
  private open = false;
  private ws?: WebSocket;
  private changes = new Listeners();
  private frames = new Listeners<[Telemetry]>();
  latest?: Telemetry;

  constructor(
    private url: string,
    private subscribeTo: Subscribe | null,
    private audio?: (w: AudioWindow) => void,
  ) {
    this.connect();
  }

  get state(): Readonly<State> {
    return this.current;
  }

  get logs(): readonly LogLine[] {
    return this.lines;
  }

  get connected() {
    return this.open;
  }

  send(a: Action) {
    if (this.ws?.readyState === WebSocket.OPEN) this.ws.send(encode(a));
  }

  subscribe(listener: () => void) {
    return this.changes.add(listener);
  }

  telemetry(listener: (t: Telemetry) => void) {
    return this.frames.add(listener);
  }

  publish(t: Telemetry) {
    this.latest = t;
    this.frames.emit(t);
  }

  private connect() {
    const ws = new WebSocket(this.url);
    this.ws = ws;
    ws.binaryType = "arraybuffer";
    ws.onopen = () => {
      this.open = true;
      if (this.subscribeTo) this.send({ action: "telemetry.subscribe", value: this.subscribeTo });
      if (this.audio) this.send({ action: "audio.subscribe", value: true });
      this.changes.emit();
    };
    ws.onclose = () => {
      this.open = false;
      this.changes.emit();
      setTimeout(() => this.connect(), RETRY_MS);
    };
    ws.onmessage = (ev) => this.receive(decodeMessage(ev.data));
  }

  private receive(m: ServerMessage) {
    switch (m.type) {
      case "state":
        this.current = { ...EMPTY, ...m.data };
        break;
      case "patch":
        this.current = { ...this.current, ...m.data };
        break;
      case "logs":
        this.lines = m.data;
        break;
      case "log":
        this.lines = [...this.lines.slice(-(MAX_LOGS - 1)), m.data];
        break;
      case "telemetry":
        return this.publish(m.data);
      case "audio":
        return this.audio?.(m.data);
      default:
        return;
    }
    this.changes.emit();
  }
}

export function hubUrl(loc: Location = location) {
  return `${loc.protocol === "https:" ? "wss:" : "ws:"}//${loc.host}/ws`;
}
