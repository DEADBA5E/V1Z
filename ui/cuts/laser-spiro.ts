import { dim, mix } from "../../web/ui/src/cuts/colors";
import { chance, ease, laser, TAU } from "../../web/ui/src/cuts/laser";

const PIECES = 420;
const SHAPES = [[5, 2], [7, 3], [8, 3], [5, 3], [9, 4], [7, 2]];

const shape = (phrase: number) => SHAPES[Math.floor(chance(phrase) * SHAPES.length)];

export default laser(({ bass, beat, colors, path }) => {
  const phrase = Math.floor(beat / 16);
  const blend = ease((beat / 16 - phrase) * 8);
  const [from, to] = [shape(phrase - 1), shape(phrase)];
  const curve = ([lobes, turns]: number[], k: number) => {
    const a = k * turns * TAU;
    const b = a * (lobes / turns - 1);
    const arm = 0.62 + 0.16 * Math.sin(beat / 5);
    return [arm * Math.cos(a) + (0.9 - arm) * Math.cos(b), arm * Math.sin(a) - (0.9 - arm) * Math.sin(b)];
  };
  const turn = (beat * TAU) / 32;
  const [c, s] = [Math.cos(turn), Math.sin(turn)];
  const size = 0.82 + 0.18 * bass;
  path(
    PIECES,
    (k) => {
      const [a, b] = [curve(from, k), curve(to, k)];
      const [x, y] = [a[0] + (b[0] - a[0]) * blend, a[1] + (b[1] - a[1]) * blend];
      return [(x * c - y * s) * size, (x * s + y * c) * size];
    },
    (k) => {
      const behind = (((beat / 2 - k * 2) % 1) + 1) % 1;
      const color = k < 0.5 ? mix(colors[0], colors[1], k * 2) : mix(colors[1], colors[0], k * 2 - 1);
      return dim(color, 0.45 + 0.55 * (1 - behind) ** 2);
    },
  );
});
