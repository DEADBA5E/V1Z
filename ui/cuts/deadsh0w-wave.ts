import { mix } from "../../web/ui/src/cuts/colors";
import { sketch } from "../../web/ui/src/cuts/sketch";

const BARS = 64;
const HZ = 32;

export default sketch(() => {
  const heard = new Array<number>(BARS).fill(0);
  let due = 0;
  return ({ bass, colors, ctx, dt, follow, height, ink, mid, treble, width }) => {
    for (due += dt * HZ; due >= 1; due--) {
      heard.shift();
      heard.push((bass + mid + treble) / 3);
    }
    const step = width / BARS;
    heard.forEach((v, i) => {
      const tall = (0.25 + 0.75 * Math.min(1, v * 0.7 + follow * 0.6)) * height;
      const k = i / (BARS - 1);
      ctx.fillStyle = ink([0.2 + 0.6 * k, 0.45, 0.9 - 0.4 * k], k < 0.5 ? mix(colors[0], colors[1], k * 2) : mix(colors[1], colors[2], k * 2 - 1), 0.9);
      ctx.fillRect(i * step, height - tall, step * 0.75, tall);
    });
  };
});
