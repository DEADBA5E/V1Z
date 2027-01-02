// The droid's display page: V1Z's hub socket for the controller state, and the
// cut layer with transitions. This page draws only the cuts (no HUD), so a cut
// change crossfades/wipes/iris's while BOTH cuts keep drawing. V1Z is not
// patched: its cut runtime (catalog, reading, the controller) is imported as
// it is.

import { sender } from "./frames";
import { CutLayer } from "./layer";
import { usePacks } from "@v1z/ui/cuts/catalog";
import { HubSocket, type Codec } from "@v1z/ui/socket";
import type { ServerMessage } from "@v1z/ui/gen/protocol";
import { decode, encode } from "@msgpack/msgpack";

function decodeMessage(data: ArrayBuffer | Uint8Array | string): ServerMessage {
  if (typeof data === "string") return JSON.parse(data) as ServerMessage;
  return decode(data instanceof Uint8Array ? data : new Uint8Array(data)) as ServerMessage;
}

const msgpack: Codec = {
  encode: (a) => encode(a) as Uint8Array<ArrayBuffer>,
  decode: decodeMessage,
};

const params = new URLSearchParams(location.search);
const rate = Number(params.get("rate")) || 20;
const conn = new HubSocket(
  `${location.protocol === "https:" ? "wss:" : "ws:"}//${location.host}/ws`,
  msgpack,
  { subscribe: { rate, points: 256 } },
);

usePacks(async (name) => (await (await fetch(`/api/packs/cut?name=${encodeURIComponent(name)}`)).json()).url);

const root = document.getElementById("root")!;
new CutLayer(conn, {
  drawn: params.has("frames") ? sender(960, 540, params.get("frames")!) : undefined,
  fps: 30,
  place: (el) => root.append(el),
  report: (text) =>
    void fetch("/api/log", {
      body: JSON.stringify({ level: "warn", source: "cuts", text }),
      headers: { "content-type": "application/json" },
      method: "POST",
    }),
  size: (detail) => [960 * detail, 540 * detail],
});
