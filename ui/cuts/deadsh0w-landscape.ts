import { mix } from "../../web/ui/src/cuts/colors";
import { LINK } from "../../web/ui/src/cuts/liquid";
import { sketch } from "../../web/ui/src/cuts/sketch";

const COLUMNS = 48;

export default sketch(() => {
  const jitter = Array.from({ length: COLUMNS }, () => Math.random());
  return ({ colors, ctx, follow, height, ink, time, width }) => {
    const step = width / COLUMNS;
    jitter.forEach((j, i) => {
      const level = (0.5 + 0.4 * Math.sin(i * 0.4 + time * 0.5) + 0.1 * j) * (0.75 + 0.5 * follow);
      ctx.fillStyle = ink(LINK, mix(colors[0], colors[1], level));
      ctx.fillRect(i * step, height * (1 - level), step * 0.7, height * level);
    });
  };
});
