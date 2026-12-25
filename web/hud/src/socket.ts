import { decode, encode } from "@msgpack/msgpack";
import type { Codec } from "@v1z/ui/socket";
import type { ServerMessage } from "@v1z/ui/gen/protocol";

export { HubSocket } from "@v1z/ui/socket";

export const PROTOCOL_VERSION = 1;

export function decodeMessage(data: ArrayBuffer | Uint8Array | string): ServerMessage {
  if (typeof data === "string") return JSON.parse(data) as ServerMessage;
  return decode(data instanceof Uint8Array ? data : new Uint8Array(data)) as ServerMessage;
}

export const msgpack: Codec = { encode: (a) => encode(a) as Uint8Array<ArrayBuffer>, decode: decodeMessage };

export function hubUrl(loc: Location = location) {
  return `${loc.protocol === "https:" ? "wss:" : "ws:"}//${loc.host}/ws`;
}
