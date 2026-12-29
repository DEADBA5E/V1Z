import { chance, laser } from "../../web/ui/src/cuts/laser";

const WALLS = 9;
const FLOORS = 5;

export default laser(({ aspect, bar, beat, colors, line, rush }) => {
  const pattern = Math.floor(bar / 2) % 3;
  const half = Math.floor(beat * 2);
  for (let back = 0; back < 6; back++) {
    const step = half - back;
    const level = (1 - (beat * 2 - step) / 6) ** 1.5;
    const at = [((step % WALLS) + WALLS) % WALLS, Math.abs((((step % 16) + 16) % 16) - 8), Math.floor(chance(step) * WALLS)][pattern];
    for (const i of rush > 0 || pattern === 1 ? [at, WALLS - 1 - at] : [at]) {
      const x = ((i / (WALLS - 1)) * 2 - 1) * aspect * 0.92;
      line([x, -1], [x, 1], colors[Math.abs(step) % 2], level);
    }
  }
  const floor = Math.floor(beat);
  for (let back = 0; back < 3; back++) {
    const y = ((Math.abs(floor - back) % FLOORS) / (FLOORS - 1)) * 1.7 - 0.85;
    line([-aspect, y], [aspect, y], colors[2], (1 - (beat - floor + back) / 3) ** 2);
  }
});
