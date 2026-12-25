import { type Controller, EMPTY, Listeners, MAX_LOGS } from "./controller";
import type { Action, AudioWindow, LogLine, ServerMessage, State, Subscribe, Telemetry } from "./gen/protocol";

const RETRY_MS = 1000;
const FINAL = new Set([4403, 4429]);
const NO_ROOM = 4404;
const ROOM_WAIT_MS = 2 * 60 * 1000;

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
  private missing = 0;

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
      if (e.code === NO_ROOM) this.missing ||= Date.now();
      if (FINAL.has(e.code) || (e.code === NO_ROOM && Date.now() - this.missing > ROOM_WAIT_MS)) this.ended = e.reason || "closed";
      else setTimeout(() => this.connect(), this.missing ? 3 * RETRY_MS : RETRY_MS);
      this.changes.emit();
    };
    ws.onmessage = (ev) => this.receive(this.codec.decode(ev.data));
  }

  private receive(m: ServerMessage) {
    this.missing = 0;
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
