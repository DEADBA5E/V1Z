import { laser, snap } from "../../web/ui/src/cuts/laser";

const BEAMS = 17;

export default laser(({ aspect, bar, bass, beat, colors, dot, kick, rush }) => {
  const open = 0.3 + 0.7 * Math.abs(Math.cos((snap(beat / 2, 1.5) * Math.PI) / 4));
  const twist = 1 + (Math.floor(bar / 4) % 3);
  const rows = rush > 0 ? 4 : 3;
  for (let row = 0; row < rows; row++) {
    const side = (row / (rows - 1)) * 2 - 1;
    for (let i = 0; i < BEAMS; i++) {
      const u = (i / (BEAMS - 1)) * 2 - 1;
      const y = side * 0.6 + (0.18 + 0.22 * bass) * Math.sin((beat / 4 + (u * twist) / 2) * Math.PI) * (row % 2 ? -1 : 1);
      dot(u * aspect * 0.94 * open, y, colors[(i + row + bar) % 2 ? 1 : 0], 0.7 + 0.3 * kick);
    }
  }
});
