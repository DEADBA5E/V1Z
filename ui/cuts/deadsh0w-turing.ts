import { GRID, LINK, liquid, WHITE, type Wipe } from "../../web/ui/src/cuts/liquid";

const COLONIES = 4;
const HALVES: Wipe[] = ["left", "right", "top", "bottom"];

const spot = () => Math.random() * GRID;
const around = (d: number) => d - Math.round(d / GRID) * GRID;

export default liquid(() => ({
  hz: 480,
  inks: [LINK, WHITE],
  seed() {
    const cells = new Float32Array(GRID * GRID * 2);
    const colonies = Array.from({ length: COLONIES }, () => [spot(), spot()]);
    for (let i = 0; i < GRID * GRID; i++) {
      cells[i * 2] = 1;
      for (const [x, y] of colonies) {
        const d2 = (around((i % GRID) - x) ** 2 + around(Math.floor(i / GRID) - y) ** 2) / 9;
        if (d2 < 9) cells[i * 2 + 1] += 0.5 * Math.exp(-d2);
      }
    }
    return cells;
  },
  shader: `
const vec2 DROP_CHANNEL = vec2(0., 1.);
const float DROP_RADIUS = 3.;
const vec2 WIPE_KEEPS = vec2(1., 0.);
vec2 react(ivec2 p, vec2 c) {
  vec2 lap = .2 * cross4(p) + .05 * corners(p) - c;
  float uvv = c.x * c.y * c.y;
  return c + vec2(.16 * lap.x - uvv + rates.x * (1. - c.x), .08 * lap.y + uvv - (rates.x + rates.y) * c.y);
}
vec3 tint(vec2 c, vec2 dx, vec2 dy) {
  float d = 1. - exp(-1.5 * c.y);
  return lit(d < .5 ? inkA * d * 2. : mix(inkA, inkB, d * 2. - 1.), vec2(dx.y, dy.y));
}`,
  stir: ({ bass, dropped, kick, treble }) => ({
    drop: kick ? { amount: 0.3 + 0.4 * bass, x: spot(), y: spot() } : undefined,
    rates: [0.029 + 0.006 * bass, 0.057 + 0.004 * treble, 0],
    wipe: dropped ? HALVES[Math.floor(Math.random() * HALVES.length)] : undefined,
  }),
}));
