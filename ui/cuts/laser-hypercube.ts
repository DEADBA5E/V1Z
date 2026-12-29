import { mix } from "../../web/ui/src/cuts/colors";
import { laser, snap, TAU } from "../../web/ui/src/cuts/laser";

const CORNERS = Array.from({ length: 16 }, (_, i) => [0, 1, 2, 3].map((axis) => ((i >> axis) & 1) * 2 - 1));
const EDGES = CORNERS.flatMap((_, i) => [0, 1, 2, 3].filter((axis) => !((i >> axis) & 1)).map((axis) => [i, i | (1 << axis), axis]));

function turn(p: number[], a: number, b: number, angle: number) {
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  [p[a], p[b]] = [p[a] * c - p[b] * s, p[a] * s + p[b] * c];
}

export default laser(({ bass, beat, colors, dot, kick, line }) => {
  const points = CORNERS.map((corner) => {
    const p = [...corner];
    turn(p, 0, 3, (snap(beat / 2, 2) * TAU) / 16);
    turn(p, 1, 2, (beat * TAU) / 48);
    turn(p, 0, 2, (beat * TAU) / 64);
    const size = (1 + 0.3 * bass) / (3 - p[3]) / (1 - p[2] / 8);
    return [p[0] * size, p[1] * size] as const;
  });
  for (const [a, b, axis] of EDGES) line(points[a], points[b], axis === 3 ? mix(colors[2], colors[0], 0.3) : colors[axis % 2], 0.6 + 0.4 * kick);
  for (const [x, y] of points) dot(x, y, colors[1], kick);
});
