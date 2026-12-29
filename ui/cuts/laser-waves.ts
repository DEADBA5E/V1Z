import { dim, mix } from "../../web/ui/src/cuts/colors";
import { laser } from "../../web/ui/src/cuts/laser";

const PIECES = 110;

export default laser(({ aspect, bar, bass, beat, colors, mid, path, rush, treble }) => {
  const bands = [bass, mid, treble, mid, bass];
  const knots = 2 + (Math.floor(bar / 4) % 3);
  bands.forEach((band, n) => {
    const level = 0.55 + 0.45 * band;
    const lift = (n / (bands.length - 1)) * 2 - 1;
    const height = 0.08 + 0.3 * band + 0.12 * rush;
    path(
      PIECES,
      (k) => {
        const x = k * 2 - 1;
        const swing = Math.sin((x * knots * (1 + n * 0.15) - (beat / 4) * (n % 2 ? -1 : 1)) * Math.PI);
        return [x * aspect, lift * 0.62 + swing * height * Math.cos((x * Math.PI) / 2.4)];
      },
      (k) => dim(mix(colors[n % 3], colors[(n + 1) % 3], Math.abs(k * 2 - 1)), level),
    );
  });
});
