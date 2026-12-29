import { mix } from "../../web/ui/src/cuts/colors";
import { laser } from "../../web/ui/src/cuts/laser";

const PIECES = 120;

export default laser(({ aspect, bass, beat, colors, path, rush }) => {
  const sheets = rush > 0 ? 3 : 2;
  for (let n = 0; n < sheets; n++) {
    const sweep = 0.62 * Math.sin((beat / 16 + n / sheets) * Math.PI * 2);
    const tilt = 0.16 * Math.sin((beat / 32 + n / 2) * Math.PI * 2);
    path(
      PIECES,
      (k) => {
        const x = (k * 2 - 1) * aspect;
        const ripple = Math.sin(x * 2.3 + beat * 0.8 + n * 2) + 0.5 * Math.sin(x * 5.1 - beat * 1.3 + n);
        return [x, sweep + tilt * x + ripple * (0.03 + 0.07 * bass)];
      },
      (k) => {
        const gap = Math.sin((k * 3 - beat / 4 + n / 3) * Math.PI * 2);
        return mix([0, 0, 0], mix(colors[n % 3], colors[(n + 1) % 3], k), Math.min(1, Math.max(0, gap * 3 + 1.8)));
      },
    );
  }
});
