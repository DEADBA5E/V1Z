import { dim } from "../../web/ui/src/cuts/colors";
import { ease, laser, snap, TAU } from "../../web/ui/src/cuts/laser";

const LIFE = 6;
const SIDES = [64, 3, 4, 6];

export default laser(({ aspect, bar, beat, colors, path, rush }) => {
  const step = rush > 0 ? 0.5 : 1;
  const sides = SIDES[Math.floor(bar / 4) % SIDES.length];
  const turn = snap(beat, 2) / 32;
  for (let born = Math.floor(beat / step) * step; born > beat - LIFE; born -= step) {
    const age = (beat - born) / LIFE;
    const radius = 0.04 + aspect * 1.25 * age ** 1.7;
    const spin = turn + (born % 2 ? -age : age) / 6;
    const color = dim(colors[Math.abs(Math.floor(born / step)) % 3], ease(age * 8) * (1 - 0.5 * age));
    path(sides, (k) => [radius * Math.cos((k + spin) * TAU), radius * Math.sin((k + spin) * TAU)], () => color);
  }
});
