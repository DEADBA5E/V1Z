import { type Controller, EMPTY, Listeners, MAX_LOGS } from "./controller";
import type { Action, AudioWindow, LogLine, ServerMessage, State, Subscribe, Telemetry } from "./gen/protocol";

const RETRY_MS = 1000;
const FINAL = new Set([4403, 4404, 4429]);

export interface Codec {
  encode(a: Action): Uint8Array<ArrayBuffer>;
  decode(data: ArrayBuffer | Uint8Array | string): ServerMessage;
}

export interface SocketOptions {
  audio?: (w: AudioWindow) => void;
  hello?: string;
  subscribe?: Subscribe;
}

export class HubSocket implements Controller {
  private current: State = { ...EMPTY };
  private lines: LogLine[] = [];
  private open = false;
  private ws?: WebSocket;
  private changes = new Listeners();
  private frames = new Listeners<[Telemetry]>();
  latest?: Telemetry;
  ended = "";

  constructor(
    private url: string,
    private codec: Codec,
    private options: SocketOptions = {},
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
    if (this.open && this.ws?.readyState === WebSocket.OPEN) this.ws.send(this.codec.encode(a));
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
      const { audio, hello, subscribe } = this.options;
      if (hello !== undefined) ws.send(hello);
      this.open = true;
      if (subscribe) this.send({ action: "telemetry.subscribe", value: subscribe });
      if (audio) this.send({ action: "audio.subscribe", value: true });
      this.changes.emit();
    };
    ws.onclose = (e) => {
      this.open = false;
      if (FINAL.has(e.code)) this.ended = e.reason || "closed";
      else setTimeout(() => this.connect(), RETRY_MS);
      this.changes.emit();
    };
    ws.onmessage = (ev) => this.receive(this.codec.decode(ev.data));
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
        return this.options.audio?.(m.data);
      default:
        return;
    }
    this.changes.emit();
  }
}
