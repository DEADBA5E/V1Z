import { GRID, LINK, liquid, WHITE } from "../../web/ui/src/cuts/liquid";

const spot = () => Math.random() * GRID;
const ahead = (d: number) => (d + GRID) % GRID < GRID / 2;

export default liquid(() => {
  let pacemaker = { x: spot(), y: spot() };
  return {
    hz: 240,
    inks: [WHITE, LINK],
    seed() {
      const cells = new Float32Array(GRID * GRID * 2);
      const [cx, cy] = [GRID * (0.3 + 0.4 * Math.random()), GRID * (0.3 + 0.4 * Math.random())];
      for (let i = 0; i < GRID * GRID; i++) {
        cells[i * 2] = ahead((i % GRID) - cx) ? 1 : 0;
        cells[i * 2 + 1] = ahead(Math.floor(i / GRID) - cy) ? 0.5 : 0;
      }
      return cells;
    },
    shader: `
const vec2 DROP_CHANNEL = vec2(1., 0.);
const float DROP_RADIUS = 4.;
const vec2 WIPE_KEEPS = vec2(0.);
vec2 react(ivec2 p, vec2 c) {
  vec2 lap = cross4(p) - 4. * c;
  float front = c.x * (1. - c.x) * (c.x - (c.y + rates.y) / rates.x) / rates.z;
  return c + vec2(front + lap.x, c.x - c.y) / 120.;
}
vec3 tint(vec2 c, vec2 dx, vec2 dy) {
  return lit(mix(inkA * (1. - exp(-1.5 * c.x)), inkB, (1. - c.x) * c.y * .8), vec2(dx.x, dy.x));
}`,
    stir({ bass, dropped, kick, snare }) {
      if (dropped) pacemaker = { x: spot(), y: spot() };
      return {
        cut: snare ? { at: spot(), vertical: Math.random() > 0.5 } : undefined,
        drop: kick ? { amount: 0.6 + 0.4 * bass, ...pacemaker } : undefined,
        rates: [0.75, 0.01, 0.02],
        wipe: dropped ? "all" : undefined,
      };
    },
  };
});
