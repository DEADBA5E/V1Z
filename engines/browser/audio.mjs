import { readFileSync } from 'node:fs';

export const sampleRate = 48000;

function roundHalfEven(v) {
  const floor = Math.floor(v);
  const diff = v - floor;
  if (diff > 0.5) return floor + 1;
  if (diff < 0.5) return floor;
  return floor % 2 === 0 ? floor : floor + 1;
}

function toPcm(v) {
  return roundHalfEven(Math.max(-1, Math.min(1, v)) * 32767);
}

function noise(n) {
  let x = Math.imul(n >>> 0, 2654435761) >>> 0;
  x = (x ^ (x >>> 15)) >>> 0;
  x = Math.imul(x, 2246822519) >>> 0;
  x = (x ^ (x >>> 13)) >>> 0;
  return (x & 0xffff) / 32768 - 1;
}

function fmod(a, b) {
  return a % b;
}

export class AudioError extends Error {}

export function openAudio(spec) {
  if (spec === 'silence') return () => [0, 0];
  if (spec === 'sine') {
    return n => {
      if (n < 0) return [0, 0];
      const t = n / sampleRate;
      return [toPcm(0.5 * Math.sin(2 * Math.PI * 220 * t)), toPcm(0.5 * Math.sin(2 * Math.PI * 330 * t))];
    };
  }
  if (spec === 'pulse') {
    return n => {
      if (n < 0) return [0, 0];
      const t = n / sampleRate;
      const beat = 0.5;
      const phase = fmod(t, beat);
      const kickPhase = 2 * Math.PI * (45 * phase + 110 * (1 - Math.exp(-phase * 30)) / 30);
      const kick = 0.9 * Math.sin(kickPhase) * Math.exp(-phase * 7);
      const hatPhase = fmod(t + beat / 2, beat);
      const hat = noise(n) * Math.exp(-hatPhase * 60) * 0.35;
      const bar = fmod(t, beat * 8);
      const chord = 0.08 * (Math.sin(2 * Math.PI * 440 * t) + Math.sin(2 * Math.PI * 554.37 * t) + Math.sin(2 * Math.PI * (bar < beat * 4 ? 659.25 : 739.99) * t));
      return [toPcm(kick + hat + chord), toPcm(kick - hat + chord)];
    };
  }
  let bytes;
  try {
    bytes = readFileSync(spec);
  } catch {
    throw new AudioError(`cannot open audio file ${spec} (expected silence, sine, pulse or a raw s16le stereo 48 kHz file)`);
  }
  const frames = Math.floor(bytes.length / 4);
  return n => n < 0 || n >= frames ? [0, 0] : [bytes.readInt16LE(n * 4), bytes.readInt16LE(n * 4 + 2)];
}

export function butterchurnWindow(source, end, size = 1024) {
  const mono = new Uint8Array(size), left = new Uint8Array(size), right = new Uint8Array(size);
  const byte = v => Math.min(255, Math.max(0, Math.floor(128 + v)));
  for (let i = 0; i < size; i++) {
    const [l, r] = source(end - size + i);
    left[i] = byte(l / 256);
    right[i] = byte(r / 256);
    mono[i] = byte((l + r) / 512);
  }
  return [mono, left, right];
}
