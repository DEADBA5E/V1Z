import { dim } from "../../web/ui/src/cuts/colors";
import { laser, snap, TAU } from "../../web/ui/src/cuts/laser";

const RINGS = 3;

export default laser(({ bar, bass, beat, colors, dot, kick, path, rush }) => {
  const breathe = 0.5 + 0.5 * Math.sin((beat / 8) * TAU);
  for (let ring = 0; ring < RINGS; ring++) {
    const count = 8 + ring * 6 + (rush > 0 ? 4 : 0);
    const radius = (0.2 + 0.32 * ring) * (0.72 + 0.28 * breathe) + 0.08 * bass;
    const turn = ((ring % 2 ? -1 : 1) * snap(beat / 2, 1.5)) / count + (beat / 96) * (ring % 2 ? -1 : 1);
    for (let i = 0; i < count; i++) {
      const angle = (i / count + turn) * TAU;
      const petal = 1 + 0.12 * Math.sin(angle * (3 + (Math.floor(bar / 4) % 3)) + beat / 2);
      dot(radius * petal * Math.cos(angle), radius * petal * Math.sin(angle), colors[(ring + (i % 2)) % 3], 0.7 + 0.3 * kick);
    }
  }
  const halo = 0.12 + 0.1 * bass;
  path(48, (k) => [halo * Math.cos(k * TAU), halo * Math.sin(k * TAU)], () => dim(colors[2], 0.4 + 0.6 * kick));
});
