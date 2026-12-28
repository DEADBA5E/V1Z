import "@fontsource-variable/inter";
import "./remote.css";
import { decode, encode } from "@msgpack/msgpack";
import "@v1z/ui";
import type { PresetPicker } from "@v1z/ui";
import type { ServerMessage } from "@v1z/ui/gen/protocol";
import { type Codec, HubSocket } from "@v1z/ui/socket";
import { cutLibrary } from "../cuts";
import { loadPlayable } from "../playable";

const banner = document.querySelector<HTMLElement>("[data-slot=banner]")!;
const panel = document.querySelector("v1z-panel")!;
const picker = document.querySelector<PresetPicker>("#picker")!;
const cutPicker = document.querySelector<PresetPicker>("#cut-picker")!;

const codec: Codec = {
  encode: (a) => encode(a) as Uint8Array<ArrayBuffer>,
  decode: (data) => (typeof data === "string" ? JSON.parse(data) : decode(data instanceof Uint8Array ? data : new Uint8Array(data))) as ServerMessage,
};

const say = (text: string) => {
  banner.textContent = text;
  banner.hidden = !text;
};

addEventListener("hashchange", () => location.reload());

const [room, key] = location.hash.slice(1).split(".");
if (!room || !key) {
  say("Open /play on the screen you want to control, press the phone button, and scan its code.");
} else {
  const relay = `${location.protocol === "https:" ? "wss:" : "ws:"}//${location.host}/relay/join/${encodeURIComponent(room)}`;
  const conn = new HubSocket(relay, codec, { hello: JSON.stringify({ key }), subscribe: { rate: 30, points: 128 } });
  let seen = false;
  const paint = () => {
    seen ||= conn.connected && !!conn.state.engine;
    panel.hidden = !seen;
    if (conn.ended) say(`${conn.ended[0].toUpperCase()}${conn.ended.slice(1)}. Scan the code on the screen again.`);
    else if (!conn.connected) say(seen ? "Reconnecting to the screen…" : "Connecting to the screen…");
    else if (!conn.state.engine) say("Waiting for the screen…");
    else say("");
    if (conn.ended) for (const p of [picker, cutPicker]) p.close();
  };
  panel.controller = conn;
  conn.subscribe(paint);
  paint();
  for (const p of [picker, cutPicker]) p.addEventListener("pick", () => p.close());
  cutPicker.library = cutLibrary();
  panel.cutPicker = cutPicker;
  loadPlayable(false).then(
    ({ lib }) => {
      picker.library = lib;
      panel.picker = picker;
    },
    () => {},
  );
}
