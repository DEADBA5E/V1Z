import type { CuePoint, Playhead, State, Telemetry } from "../gen/protocol";
import { columnsOf } from "../track";

const ENERGY_HZ = 20;
const FALLBACK_BPM = 120;
const FALLBACK_SECONDS = 600;
const PHRASE_BEATS = 32;
const BEATS_PER_BAR = 4;

export interface Moment {
  bar: number;
  kind: "drop" | "phrase";
  strength: number;
  t: number;
}

type Curve = "low" | "mid" | "high" | "full";

export interface Reading {
  live: boolean;
  bar_beat: number[];
  bars: number[];
  beats: number[];
  beats_per_bar: number;
  bpm: number;
  cues: { mix16: never[]; novelty8: never[] };
  derived: Moment[];
  duration: number;
  energy: Record<Curve, number[]> & { hz: number };
  key: { camelot: string; confidence: number; label: string };
  moments: Moment[];
  novelty: number[];
  phrases: number[];
  slug: string;
  title: string;
  wave: Uint8Array;
  waveform: { count: number; entry_bytes: number; kind: string; rate: number };
}

export type Playing = Pick<State, "now" | "playhead" | "waveform">;

export const trackBpm = ({ now, playhead }: Playing) => now.bpm / (playhead.tempo || 1) || FALLBACK_BPM;

export const sourceOf = (s: Playing) => [s.now.player, s.now.title, trackBpm(s).toFixed(1), s.waveform.duration, s.waveform.columns.length, s.waveform.cues.length].join("|");

function bandsOf(columns: Uint8Array): (share: number) => [number, number, number] {
  const count = Math.floor(columns.length / 3);
  if (!count) return () => [0.8, 0.6, 0.6];
  const loudest = [1, 1, 1];
  for (let i = 0; i < count * 3; i++) loudest[i % 3] = Math.max(loudest[i % 3], columns[i]);
  return (share) => {
    const at = Math.min(count - 1, Math.max(0, Math.floor(share * count))) * 3;
    return [columns[at] / loudest[0], columns[at + 1] / loudest[1], columns[at + 2] / loudest[2]];
  };
}

const lineUp = (cue: Readonly<CuePoint> | undefined, len: number) => (cue ? cue.time / 1000 - (cue.beat - 1) * len : 0);

export function readingOf(s: Playing): Reading {
  const bpm = trackBpm(s);
  const len = 60 / bpm;
  const duration = s.waveform.duration || FALLBACK_SECONDS;
  const columns = columnsOf(s.waveform.columns);
  const bandsAt = bandsOf(columns);
  const start = lineUp(s.waveform.cues.find((c) => c.beat > 0), len);
  const count = Math.ceil(duration / len);
  const beats = Array.from({ length: count }, (_, i) => i * len);
  const bar_beat = beats.flatMap((_, i) => (i % BEATS_PER_BAR ? [] : [i]));

  const energy: Reading["energy"] = { full: [], high: [], hz: ENERGY_HZ, low: [], mid: [] };
  for (let i = 0; i < duration * ENERGY_HZ; i++) {
    const t = i / ENERGY_HZ;
    const phase = (t / len) % 1;
    const [l, m, h] = bandsAt((t + start) / duration);
    const [low, mid, high] = [l * (1 - phase) ** 1.5, m * (1 - phase / 2), h * (1 - ((phase * 2) % 1))];
    energy.low.push(low);
    energy.mid.push(mid);
    energy.high.push(high);
    energy.full.push((low + mid + high) / 3);
  }

  const drops = new Set(s.waveform.cues.filter((c) => c.beat > 0 && c.beat <= count).map((c) => c.beat - 1));
  const moments: Moment[] = beats.flatMap((t, i) => {
    if (!drops.has(i) && i % PHRASE_BEATS) return [];
    return [{ bar: Math.floor(i / BEATS_PER_BAR) + 1, kind: drops.has(i) ? "drop" : "phrase", strength: 1, t }];
  });

  return {
    bar_beat,
    bars: bar_beat.map((i) => beats[i]),
    beats,
    beats_per_bar: BEATS_PER_BAR,
    bpm,
    cues: { mix16: [], novelty8: [] },
    derived: moments,
    duration,
    energy,
    key: { camelot: /^\d{1,2}[AB]$/.test(s.now.key) ? s.now.key : "8A", confidence: 1, label: s.now.key },
    live: !columns.length,
    moments,
    novelty: beats.map(() => 0),
    phrases: moments.map((m) => m.t),
    slug: "live",
    title: s.now.title,
    wave: columns.length ? columns : new Uint8Array(3),
    waveform: { count: Math.max(1, Math.floor(columns.length / 3)), entry_bytes: 3, kind: "three_band_detail", rate: Math.max(1, columns.length / 3) / duration },
  };
}

export function hear({ energy, live }: Reading, t: number, { bass, mid, treb }: Pick<Telemetry, "bass" | "mid" | "treb">) {
  if (!live) return;
  const level = (v: number) => Math.min(1, Math.max(0, v / 2));
  const [low, middle, high] = [level(bass), level(mid), level(treb)];
  const at = Math.floor(t * ENERGY_HZ);
  for (let i = at; i <= at + 2 && i < energy.low.length; i++) {
    energy.low[i] = low;
    energy.mid[i] = middle;
    energy.high[i] = high;
    energy.full[i] = (low + middle + high) / 3;
  }
}

export function momentAt({ bpm, energy, moments }: Reading, time: number) {
  const at = Math.min(energy.low.length - 1, Math.floor(time * ENERGY_HZ));
  const drop = moments.filter((m) => m.kind === "drop" && m.t <= time).at(-1);
  const beats = bpm / 60;
  return { bass: energy.low[at], beat: time * beats, drop: drop ? (time - drop.t) * beats : Infinity, mid: energy.mid[at], treble: energy.high[at] };
}

export class BeatClock {
  t = 0;
  private beat = -1;
  private heard = 0;
  private paused = 0;

  at(head: Readonly<Playhead>, bpm: number, now: number): number {
    return (this.t = this.read(head, bpm, now));
  }

  private read(head: Readonly<Playhead>, bpm: number, now: number): number {
    const len = 60 / bpm;
    if (!head.beat) return (now / 1000) % FALLBACK_SECONDS;
    if (head.beat !== this.beat) {
      this.beat = head.beat;
      this.heard = now;
      this.paused = 0;
    }
    if (head.playing) this.paused = Math.min(1, ((now - this.heard) / 1000 / len) * (head.tempo || 1));
    return (this.beat - 1 + this.paused) * len;
  }
}
