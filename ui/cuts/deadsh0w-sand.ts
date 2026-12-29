import { type Color, dim } from "../../web/ui/src/cuts/colors";
import { sketch } from "../../web/ui/src/cuts/sketch";

const GRAINS = 720;
const SAND: Color = [0.84, 0.72, 0.54];

const wrap = (v: number) => v - Math.floor(v);

export default sketch(() => {
  const grains = Array.from({ length: GRAINS }, () => ({
    bright: 0.25 + Math.random() * 0.75,
    size: 2 + Math.random() * 3.2,
    vx: (Math.random() - 0.5) * 0.08,
    vy: 0.02 + Math.random() * 0.1,
    x: Math.random(),
    y: Math.random(),
  }));
  return ({ colors, ctx, dt, follow, height, ink, scale, width }) => {
    grains.forEach((g, i) => {
      g.x = wrap(g.x + g.vx * dt);
      g.y = wrap(g.y + g.vy * dt);
      const size = (g.size + follow * 3) * scale;
      const level = 0.45 + 0.55 * g.bright * (0.6 + 0.4 * follow);
      ctx.fillStyle = ink(dim(SAND, level), dim(colors[i % 3], level));
      ctx.fillRect(g.x * width, g.y * height, size, size);
    });
  };
});
