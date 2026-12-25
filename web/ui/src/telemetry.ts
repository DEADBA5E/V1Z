import type { Telemetry } from "./gen/protocol";

const MINUTE_MS = 60_000;

export function waveform(t: Telemetry): Int8Array {
  const w = t.waveform instanceof Uint8Array ? t.waveform : new Uint8Array(t.waveform as ArrayLike<number>);
  return new Int8Array(w.buffer, w.byteOffset, w.byteLength);
}

export function spectrum(t: Telemetry): Uint8Array {
  return t.spectrum instanceof Uint8Array ? t.spectrum : new Uint8Array(t.spectrum as ArrayLike<number>);
}

export class MissedRate {
  private history: [number, number][] = [];

  push(now: number, missed: number): number {
    this.history.push([now, missed]);
    while (this.history.length > 1 && now - this.history[0][0] > MINUTE_MS) this.history.shift();
    return Math.max(0, missed - this.history[0][1]);
  }
}
