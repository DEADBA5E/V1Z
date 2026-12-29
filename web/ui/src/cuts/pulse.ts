import type { Frame } from "./cut";

const ATTACK_SECONDS = 0.03;
const LONGEST_STEP = 0.1;
const RELEASE_SECONDS = 0.25;

export interface Beat {
  dt: number;
  dropped: boolean;
  follow: number;
  kick: boolean;
  snare: boolean;
}

export function pulse(): (frame: Frame) => Beat {
  let beat = -1;
  let drop = Infinity;
  let follow = 0;
  let last: number | undefined;
  return (frame) => {
    const dt = Math.min(LONGEST_STEP, Math.max(0, frame.time - (last ?? frame.time)));
    const whole = Math.floor(frame.beat);
    const kick = whole !== beat;
    const dropped = frame.drop < drop && frame.drop < 1;
    follow += (frame.bass - follow) * (1 - Math.exp(-dt / (frame.bass > follow ? ATTACK_SECONDS : RELEASE_SECONDS)));
    [beat, drop, last] = [whole, frame.drop, frame.time];
    return { dropped, dt, follow, kick, snare: kick && whole % 16 === 15 };
  };
}
