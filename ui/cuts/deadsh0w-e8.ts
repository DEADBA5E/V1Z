import { bright } from "../../web/ui/src/cuts/colors";
import { WHITE } from "../../web/ui/src/cuts/liquid";
import { sketch } from "../../web/ui/src/cuts/sketch";

const LINK = 0.2;
const POINTS = 40;

export default sketch(() => {
  const spots = Array.from({ length: POINTS }, () => [0.1 + 0.8 * Math.random(), 0.1 + 0.8 * Math.random()]);
  return ({ colors, ctx, follow, height, ink, scale, width }) => {
    const reach = LINK * Math.min(width, height) * (0.5 + follow) * 1.4;
    const points = spots.map(([x, y]) => [x * width, y * height]);
    ctx.lineWidth = 1.5 * scale;
    points.forEach(([x0, y0], i) => {
      for (const [x1, y1] of points.slice(i + 1)) {
        const far = Math.hypot(x0 - x1, y0 - y1) / reach;
        if (far >= 1) continue;
        ctx.strokeStyle = ink(WHITE, bright(colors[i % 2]), 0.8 * (1 - far));
        ctx.beginPath();
        ctx.moveTo(x0, y0);
        ctx.lineTo(x1, y1);
        ctx.stroke();
      }
    });
    const dot = 4 * scale;
    points.forEach(([x, y], i) => {
      ctx.fillStyle = ink(WHITE, bright(colors[(i % 2) + 1]), 0.85);
      ctx.fillRect(x - dot / 2, y - dot / 2, dot, dot);
    });
  };
});
