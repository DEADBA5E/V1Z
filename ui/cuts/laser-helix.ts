import { laser, TAU } from "../../web/ui/src/cuts/laser";

const RUNGS = 26;

export default laser(({ aspect, bar, bass, beat, colors, dot, kick, line }) => {
  const lean = (bar % 8 < 4 ? 1 : -1) * 0.18;
  for (let i = 0; i < RUNGS; i++) {
    const u = (((i + beat / 2) / RUNGS) % 1) * 2 - 1;
    const angle = u * TAU * 1.25 + (beat * TAU) / 16;
    const swing = (0.42 + 0.3 * bass) * Math.sin(angle);
    const depth = 0.5 + 0.5 * Math.cos(angle);
    const x = u * aspect * 1.05;
    dot(x, u * lean + swing, colors[0], 0.35 + 0.65 * depth);
    dot(x, u * lean - swing, colors[1], 1 - 0.65 * depth);
    if (i % 2 === 0) line([x, u * lean + swing], [x, u * lean - swing], colors[2], 0.25 + 0.5 * kick);
  }
});
