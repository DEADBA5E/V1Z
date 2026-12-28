import type { Telemetry } from "./gen/protocol";

export function waveform(t: Telemetry): Int8Array {
  const w = t.waveform instanceof Uint8Array ? t.waveform : new Uint8Array(t.waveform as ArrayLike<number>);
  return new Int8Array(w.buffer, w.byteOffset, w.byteLength);
}

export function spectrum(t: Telemetry): Uint8Array {
  return t.spectrum instanceof Uint8Array ? t.spectrum : new Uint8Array(t.spectrum as ArrayLike<number>);
}
