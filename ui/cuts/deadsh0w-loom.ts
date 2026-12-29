import { type Color, mix } from "../../web/ui/src/cuts/colors";
import { sketch } from "../../web/ui/src/cuts/sketch";

const SEGMENTS = 64;
const TAU = Math.PI * 2;
const WARPS = 16;
const WEFTS = 14;

const rainbow = (turn: number, light: number): Color => [0, 1 / 3, 2 / 3].map((shift) => light + 0.33 * Math.cos((turn - shift) * TAU)) as unknown as Color;

export default sketch(() => ({ colors, ctx, follow, height, ink, scale, time, width }) => {
  const sway = (0.02 + follow * 0.05) * width;
  const thread = (turn: number, light: number, alpha: number, at: (s: number) => [number, number]) => {
    const across = Math.abs((((turn % 1) + 1) % 1) * 2 - 1);
    ctx.strokeStyle = ink(rainbow(turn, light), across < 0.5 ? mix(colors[0], colors[1], across * 2) : mix(colors[1], colors[2], across * 2 - 1), alpha);
    ctx.beginPath();
    for (let i = 0; i <= SEGMENTS; i++) ctx.lineTo(...at(i / SEGMENTS));
    ctx.stroke();
  };
  ctx.lineWidth = 1.5 * scale;
  for (let i = 0; i <= WARPS; i++) {
    thread((i / WARPS) * 0.5 + time / 18, 0.6, 0.85, (s) => [(i / WARPS) * width + sway * Math.sin(s * TAU * 2 + i * 0.7 + time * 1.1), s * height]);
  }
  for (let j = 0; j <= WEFTS; j++) {
    thread((j / WEFTS) * 0.5 + time / 18 + 0.08, 0.55, 0.6, (s) => [s * width, (j / WEFTS) * height + sway * 0.6 * Math.sin(s * TAU * 2 + j * 0.9 + time * 0.9)]);
  }
});
