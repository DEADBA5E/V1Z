import type { State } from "./gen/protocol";

const GAP_MS = 2_000;
const REARM_MS = 10_000;
const STEP = 4;

type Mix = Pick<State, "viz_opacity" | "art_opacity" | "art_warp">;

const mix = (viz_opacity: number, art_opacity: number, art_warp: number): Mix => ({ viz_opacity, art_opacity, art_warp });
const MIXES = [mix(1, 0.4, 0.3), mix(0.5, 1, 1), mix(1, 0, 0), mix(0.35, 0.9, 0.4), mix(1, 1, 0.8), mix(0.8, 0.6, 1)];
const FADERS = ["viz_opacity", "art_opacity", "art_warp"] as const;

export class Autopilot {
  private held = false;
  private manual?: Mix;
  private mixed?: Mix;
  private turn = 0;

  set(on: boolean, s: Readonly<State>): Partial<State> {
    if (on === s.autopilot) return {};
    const patch: Partial<State> = { autopilot: on };
    if (on) {
      this.held = !s.auto_switch;
      this.manual = mix(s.viz_opacity, s.art_opacity, s.art_warp);
    } else {
      for (const f of FADERS) if (this.manual && this.mixed?.[f] === s[f]) patch[f] = this.manual[f];
    }
    if (this.held) patch.auto_switch = on;
    this.mixed = undefined;
    return patch;
  }

  mix(s: Readonly<State>): Mix {
    const next = MIXES[this.turn++ % MIXES.length];
    this.mixed = s.art && s.art_image ? next : { ...next, viz_opacity: 1 };
    return this.mixed;
  }
}

export interface CuePoint {
  beat?: number;
  hot?: string;
  name?: string;
}

export interface CueDeck {
  player: number;
  playing: boolean;
  master: boolean;
  beat?: number;
  trackId?: number;
  track?: { cues?: CuePoint[] };
}

interface Head {
  beat: number;
  playing: boolean;
  track: number;
}

function played(before: Head, now: Head): [from: number, to: number] | undefined {
  if (before.track !== now.track || !now.playing || !now.beat) return undefined;
  const n = now.beat - before.beat;
  if (n < 0 || n > STEP) return [now.beat - 1, now.beat];
  if (!before.playing) return [before.beat, now.beat];
  return n ? [before.beat + 1, now.beat] : undefined;
}

export class Cues {
  private fired = -Infinity;
  private heads = new Map<number, Head>();
  private hits = new Map<string, number>();

  observe(decks: readonly CueDeck[], focus: number, now: number): string | undefined {
    const lead = (decks.find((d) => d.master && d.playing) ?? decks.find((d) => d.player === focus))?.player;
    const heads = new Map<number, Head>();
    let hit: { key: string; label: string } | undefined;
    for (const d of decks) {
      const head = { beat: d.beat ?? 0, playing: d.playing, track: d.trackId ?? 0 };
      heads.set(d.player, head);
      const before = this.heads.get(d.player);
      const beats = before && played(before, head);
      if (!beats || d.player !== lead) continue;
      const cue = d.track?.cues?.filter((c) => c.beat && c.beat >= beats[0] && c.beat <= beats[1]).at(-1);
      if (cue) hit = { key: `${d.player}/${head.track}/${cue.beat}`, label: cue.name || cue.hot || `at beat ${cue.beat}` };
    }
    this.heads = heads;
    for (const [key, at] of this.hits) if (now - at >= REARM_MS) this.hits.delete(key);
    if (!hit) return undefined;
    const looped = this.hits.has(hit.key);
    this.hits.set(hit.key, now);
    if (looped || now - this.fired < GAP_MS) return undefined;
    this.fired = now;
    return hit.label;
  }
}
