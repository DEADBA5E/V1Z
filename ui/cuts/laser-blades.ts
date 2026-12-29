import { chance, ease, laser, snap, TAU } from "../../web/ui/src/cuts/laser";

export default laser(({ aspect, bar, bass, beat, colors, line, rush }) => {
  const blades = (rush > 0 ? 10 : 6) + 2 * Math.floor(chance(Math.floor(bar / 2)) * 3);
  const reach = Math.hypot(aspect, 1);
  for (const way of [1, -1]) {
    const turn = (way * snap(beat, 2)) / (blades * 2) + (way * beat) / 64;
    for (let i = 0; i < blades; i++) {
      const angle = (i / blades + turn) * TAU;
      const [x, y] = [Math.cos(angle), Math.sin(angle)];
      const inner = 0.08 + 0.2 * bass + (way < 0 ? 0.12 : 0);
      const outer = way < 0 ? inner + (reach - inner) * ease(0.35 + 0.65 * bass) : reach;
      line([x * inner, y * inner], [x * outer, y * outer], colors[way > 0 ? i % 2 : 2], way > 0 ? 0.9 : 0.7);
    }
  }
});
