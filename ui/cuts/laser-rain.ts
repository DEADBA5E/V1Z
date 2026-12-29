import { chance, laser } from "../../web/ui/src/cuts/laser";

const DROPS = 34;

export default laser(({ aspect, bar, beat, colors, dot, line, rush, treble }) => {
  const up = Math.floor(bar / 8) % 2 ? -1 : 1;
  for (let i = 0; i < DROPS; i++) {
    const run = (beat * (rush > 0 ? 2 : 1)) / (2 + 2 * Math.floor(chance(i) * 3)) + chance(i + 50);
    const x = (chance(i * 7 + Math.floor(run)) * 2 - 1) * aspect * 0.96;
    const y = up * (1.15 - 2.5 * (run - Math.floor(run)));
    const color = colors[i % 3];
    dot(x, y, color);
    line([x, y], [x, y + up * (0.1 + 0.45 * treble)], color, 0.6);
  }
});
