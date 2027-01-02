import { ease } from "./laser";
import type { Reading } from "./reading";

const RUSH_BEATS = 8;
const BAR_BEATS = 4;
const QUIET = 0.4;

const mean = (levels: number[]) => levels.reduce((sum, v) => sum + v, 0) / (levels.length || 1);

export function sweepOf({ bpm, energy, live, moments }: Reading): (time: number) => number {
  const beats = bpm / 60;
  const cues = moments.filter((m) => m.kind === "drop").map((m) => Math.round(m.t * beats));
  const loud = mean(energy.low) * QUIET;
  const swings = new Map<number, number>();
  const swing = (bar: number) => {
    let found = swings.get(bar);
    if (found === undefined) {
      const [from, to] = [bar, bar + 1].map((b) => Math.max(0, Math.round(((b * BAR_BEATS) / beats) * energy.hz)));
      found = live || mean(energy.low.slice(from, to)) >= loud ? 1 : 0;
      swings.set(bar, found);
    }
    return found;
  };
  return (time) => {
    const beat = time * beats;
    const whole = Math.floor(beat);
    const bar = Math.floor(whole / BAR_BEATS);
    const cue = cues.filter((c) => c <= whole && c > whole - RUSH_BEATS).at(-1);
    const sweeps = cue === undefined ? 1 : (whole - cue) % 4 === 3 ? 4 : 2;
    const side = (cue ?? whole) % 2 ? -1 : 1;
    const before = swing(bar - 1);
    const reach = before + (swing(bar) - before) * ease(beat - bar * BAR_BEATS);
    return reach * side * Math.cos((beat - whole) * sweeps * Math.PI);
  };
}
