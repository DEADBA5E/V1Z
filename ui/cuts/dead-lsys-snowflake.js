// dead-lsys-snowflake — a snowflake grown by diffusion, frozen six ways.
//
// A snowflake is a crystal of ice grown from a seed in supersaturated air.
// Water molecules diffuse in from far away and freeze onto the surface; a
// molecule is far more likely to reach a protruding tip than to find its way
// into a recess between arms, so the crystal screens its own flanks and the
// growth runs away into six arms — one for each direction of the hexagonal
// ice lattice. The rule is diffusion-limited aggregation (Witten & Sander):
// walkers wander in from a ring around the seed, and the first settled cell
// they touch, they join. Run it on a triangular lattice (six neighbours) and
// the sixfold symmetry is the lattice's own; the arms stay thin because the
// tips are fed while the fjords starve. The bass is the supersaturation — it
// feeds the walkers and fattens the arms; the highs light the growing tips,
// the last cells to freeze. A drop melts the flake and a new one seeds.
// Light on nothing: only the ice is drawn.

const R = 54;            // lattice radius
const CELLS = 3000;      // cells in a full flake
const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

// the last drop at or before t; the track's start is the first seeding
function lastDrop(r, t) {
  let out = { t: 0, n: 0 };
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = { t: m.t, n }; } }
  return { ...out, age: t - out.t };
}

function prng(seed) {
  let s = (seed >>> 0) || 1;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}

// --- the aggregation, simulated once per seeding and cached ---
// A triangular lattice: (i, j) has the six neighbours below, and maps to the
// plane as (i + j/2, j·√3/2), which keeps the six directions at 60°.

const NB = [[1, 0], [-1, 0], [0, 1], [0, -1], [1, -1], [-1, 1]];
let sim = { drop: -1, cells: null, maxR: 0 };

function grown(drop) {
  if (sim.drop === drop.n) return sim;
  const rnd = prng((0x50f ^ (drop.n * 224737)) >>> 0);
  const W = 2 * R + 3;
  const settled = new Uint8Array(W * W);
  const at = (i, j) => (i + R + 1) * W + (j + R + 1);
  settled[at(0, 0)] = 1;
  const cells = [0, 0];          // flat [i0, j0, i1, j1, ...] in freeze order
  let maxR = 1;

  while (cells.length / 2 < CELLS) {
    // release a walker on a ring just outside the flake's present extent, and
    // kill it if it wanders past the deposition boundary
    const spawnR = Math.min(maxR + 3, R + 2);
    const a = rnd() * TAU;
    let i = Math.round(Math.cos(a) * spawnR);
    let j = Math.round(Math.sin(a) * spawnR);
    for (let s = 0; s < 6000; s++) {
      const rr = Math.hypot(i, j);
      if (rr > R + 8) break;                    // wandered off: respawn
      let stuck = false;
      for (const [di, dj] of NB) if (settled[at(i + di, j + dj)]) { stuck = true; break; }
      if (stuck) {
        settled[at(i, j)] = 1;
        cells.push(i, j);
        if (rr > maxR) maxR = rr;
        break;
      }
      const [di, dj] = NB[(rnd() * 6) | 0];
      i += di; j += dj;
    }
  }

  sim = { drop: drop.n, cells: new Int32Array(cells), maxR };
  return sim;
}

export default {
  name: "dead-lsys-snowflake",
  about: "a snowflake grown by diffusion-limited aggregation on a triangular lattice, so the sixfold ice lattice makes six dendritic arms; the bass feeds the walkers, the highs light the freezing tips, a drop melts and reseeds it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const s = grown(d);

    ctx.clearRect(0, 0, w, h);

    const total = s.cells.length / 2;
    const frac = Math.min(1, d.age / 16);
    const shown = Math.max(6, Math.floor(total * frac));

    // map the lattice to the frame, one arm standing up (rotate by 30°)
    const cell = (Math.min(w, h) * 0.44) / R;
    const cx = w / 2, cy = h / 2;
    const C = Math.cos(Math.PI / 6), S = Math.sin(Math.PI / 6);
    const X = (i, j) => cx + ((i + j * 0.5) * C - (j * 0.8660254) * S) * cell;
    const Y = (i, j) => cy + ((i + j * 0.5) * S + (j * 0.8660254) * C) * cell;

    const ink = 0.55 + 0.45 * c.full;
    ctx.globalCompositeOperation = "lighter";

    // the ice in three age bands, batched; the newest — the freezing front —
    // catches the highs. The arm tips are the last cells to freeze.
    const front = shown - Math.min(shown * 0.14, 240);
    const dot = Math.max(0.9, cell * 0.52 * (0.7 + 0.5 * c.low));
    for (let band = 0; band < 3; band++) {
      const alpha = [0.2, 0.38, 0.62][band] * ink;
      const rr = dot * [0.8, 1, 1.3][band];
      ctx.fillStyle = `rgba(255,250,246,${alpha})`;
      ctx.beginPath();
      let any = false;
      for (let k = 0; k < shown; k++) {
        const want = k >= front ? 2 : (k / total < 0.35 ? 0 : 1);
        if (want !== band) continue;
        const i = s.cells[2 * k], j = s.cells[2 * k + 1];
        const x = X(i, j), y = Y(i, j);
        ctx.moveTo(x + rr, y);
        ctx.arc(x, y, rr, 0, TAU);
        any = true;
      }
      if (any) ctx.fill();
    }

    // the arm tips glow with the highs: the last cells to freeze
    if (c.high > 0.12) {
      ctx.fillStyle = `rgba(255,255,252,${0.5 * c.high * ink})`;
      ctx.beginPath();
      const rr = Math.max(1, dot * 1.5);
      for (let k = Math.max(0, shown - 90); k < shown; k++) {
        const i = s.cells[2 * k], j = s.cells[2 * k + 1];
        const x = X(i, j), y = Y(i, j);
        ctx.moveTo(x + rr, y);
        ctx.arc(x, y, rr, 0, TAU);
      }
      ctx.fill();
    }

    // the seed crystal burns at the heart of the flake
    const sx = X(0, 0), sy = Y(0, 0);
    const g = ctx.createRadialGradient(sx, sy, 0, sx, sy, cell * 5);
    g.addColorStop(0, `rgba(255,255,252,${0.5 * ink})`);
    g.addColorStop(1, "rgba(255,250,246,0)");
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(sx, sy, cell * 5, 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
