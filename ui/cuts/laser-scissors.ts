import { laser, snap } from "../../web/ui/src/cuts/laser";

export default laser(({ aspect, bar, beat, colors, kick, line, rush }) => {
  const sheets = rush > 0 ? 4 : 3;
  const swing = Math.sin((snap(beat / 2, 1.5) * Math.PI) / 4);
  const upright = Math.floor(bar / 4) % 2 === 1;
  for (let i = 0; i < sheets; i++) {
    const spread = (i + 1) / sheets;
    for (const way of [-1, 1]) {
      const angle = way * swing * spread * 1.1 + 0.12 * Math.sin((beat / 16) * Math.PI);
      const [x, y] = upright ? [Math.sin(angle), Math.cos(angle)] : [Math.cos(angle), Math.sin(angle)];
      const reach = aspect * 1.4;
      line([-x * reach, -y * reach], [x * reach, y * reach], colors[(i + (way > 0 ? 1 : 0)) % 3], 0.65 + 0.35 * kick);
    }
  }
});
