import { decode, encode } from "@msgpack/msgpack";
import { createSignal } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import type { Action, AudioWindow, LogLine, ServerMessage, State, Telemetry } from "@v1z/ui/gen/protocol";
import { ArtEffect, HudMode } from "@v1z/ui/gen/protocol";

export const PROTOCOL_VERSION = 1;
const MAX_LOGS = 500;

export function decodeMessage(data: ArrayBuffer | Uint8Array | string): ServerMessage {
  if (typeof data === "string") return JSON.parse(data) as ServerMessage;
  return decode(data instanceof Uint8Array ? data : new Uint8Array(data)) as ServerMessage;
}

export function waveform(t: Telemetry): Int8Array {
  const w = t.waveform instanceof Uint8Array ? t.waveform : new Uint8Array(t.waveform as ArrayLike<number>);
  return new Int8Array(w.buffer, w.byteOffset, w.byteLength);
}

export function spectrum(t: Telemetry): Uint8Array {
  return t.spectrum instanceof Uint8Array ? t.spectrum : new Uint8Array(t.spectrum as ArrayLike<number>);
}

const emptyState: State = {
  mode: HudMode.Full,
  url: "",
  host: "",
  output: "",
  scene: "",
  engine: "",
  preset: "",
  presets: 0,
  auto_switch: false,
  switch_seconds: 0,
  audio: "",
  art: false,
  art_image: "",
  art_images: 0,
  art_effect: ArtEffect.None,
  art_warp_source: "",
  viz_opacity: 1,
  art_opacity: 1,
  art_warp: 0,
  art_grade: 0,
  hud_opacity: 1,
  art_follow: false,
  art_palette: "",
  palettes: [],
  web: false,
  web_layers: 0,
  link: "",
  decks: [],
  focus: 0,
  now: { player: 0, title: "", artist: "", album: "", key: "", bpm: 0, art: "" },
};

export function connect(opts: { rate: number; points: number } | null, audio?: (w: AudioWindow) => void) {
  const [state, setState] = createStore<State>({ ...emptyState });
  const [logs, setLogs] = createSignal<LogLine[]>([]);
  const [connected, setConnected] = createSignal(false);
  let telemetry: Telemetry | undefined;
  const listeners = new Set<(t: Telemetry) => void>();
  let ws: WebSocket | undefined;

  const send = (a: Action) => {
    if (ws?.readyState === WebSocket.OPEN) ws.send(encode(a));
  };

  const open = () => {
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    ws = new WebSocket(`${proto}//${location.host}/ws`);
    ws.binaryType = "arraybuffer";
    ws.onopen = () => {
      setConnected(true);
      if (opts) send({ action: "telemetry.subscribe", value: opts });
      if (audio) send({ action: "audio.subscribe", value: true });
    };
    ws.onclose = () => {
      setConnected(false);
      setTimeout(open, 1000);
    };
    ws.onmessage = (ev) => {
      const m = decodeMessage(ev.data);
      switch (m.type) {
        case "state":
          setState(reconcile({ ...emptyState, ...m.data }));
          break;
        case "patch":
          setState(m.data);
          break;
        case "logs":
          setLogs(m.data);
          break;
        case "log":
          setLogs((l) => (l.length >= MAX_LOGS ? [...l.slice(l.length - MAX_LOGS + 1), m.data] : [...l, m.data]));
          break;
        case "telemetry":
          telemetry = m.data;
          listeners.forEach((f) => f(m.data));
          break;
        case "audio":
          audio?.(m.data);
          break;
      }
    };
  };
  open();

  return {
    state,
    logs,
    connected,
    send,
    latest: () => telemetry,
    publish: (t: Telemetry) => {
      telemetry = t;
      listeners.forEach((f) => f(t));
    },
    onTelemetry: (f: (t: Telemetry) => void) => {
      listeners.add(f);
      return () => listeners.delete(f);
    },
  };
}

export type Connection = ReturnType<typeof connect>;
