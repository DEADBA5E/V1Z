import type { Audio } from "../layers";

const ATTACK_SECONDS = 0.03;
const RELEASE_SECONDS = 0.25;
const HIT = 1.25;
const REARM = 1.05;
const HIT_GAP_SECONDS = 0.2;
const DROP_SECONDS = 6;
const BREAKDOWN_SECONDS = 2;
const QUIET_LEVEL = 0.25;
const LOUD_LEVEL = 0.5;

export interface Reading {
  breakdown: boolean;
  drop: boolean;
  dt: number;
  follow: number;
  full: number;
  high: number;
  kick: boolean;
  low: number;
  snare: boolean;
  time: number;
}

const level = (band: number) => Math.min(1, Math.max(0, band / 2));

class Onset {
  private armed = true;
  private since = Infinity;

  hit(band: number, dt: number): number | undefined {
    this.since += dt;
    if (band < REARM) this.armed = true;
    if (!this.armed || band < HIT || this.since < HIT_GAP_SECONDS) return undefined;
    this.armed = false;
    const gap = this.since;
    this.since = 0;
    return gap;
  }
}

export class Signal {
  private bass = new Onset();
  private breaking = false;
  private follow = 0;
  private loud = false;
  private quietFor = 0;
  private treb = new Onset();

  read({ bass, dt, mid, time, treb }: Audio): Reading {
    const low = level(bass);
    const high = level(treb);
    this.follow += (low - this.follow) * (1 - Math.exp(-dt / (low > this.follow ? ATTACK_SECONDS : RELEASE_SECONDS)));
    const gap = this.bass.hit(bass, dt);
    const snare = this.treb.hit(treb, dt) !== undefined && bass < 1;
    return {
      breakdown: this.breakdown(low, dt),
      drop: gap !== undefined && gap >= DROP_SECONDS && Number.isFinite(gap),
      dt,
      follow: this.follow,
      full: (low + level(mid) + high) / 3,
      high,
      kick: gap !== undefined,
      low,
      snare,
      time,
    };
  }

  private breakdown(low: number, dt: number): boolean {
    this.loud = this.loud || low > LOUD_LEVEL;
    if (!this.loud || low > QUIET_LEVEL) {
      this.quietFor = 0;
      this.breaking = false;
      return false;
    }
    this.quietFor += dt;
    if (this.breaking || this.quietFor < BREAKDOWN_SECONDS) return false;
    this.breaking = true;
    return true;
  }
}
