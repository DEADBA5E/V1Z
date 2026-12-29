// dead-lsys-coral — a coral head grown by diffusion-limited aggregation.
//
// Witten & Sander's DLA (1981): particles wander a random walk, and the first
// branch of the cluster they touch, they join. The tips of the cluster screen
// the inner fjords from the walkers, so the growth reaches out in delicate
// dendrites — the same rule a coral follows as it filters the current, and
// the reason a coral is a fractal. Here the walkers drift in from a ring
// around the head, and the head is a fan of branches rising off the rock.
// The bass is the feed: each kick sends a fresh school of walkers in. The
// highs light the growing tips, the newest polyps. A drop seeds a new head on
// a new rock. Light on nothing: only the colony's skeleton is drawn.

const CLUSTER_MAX = 3200;    // settled particles in a full head
const WALKERS = 90;          // walkers in the water at once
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
// The frame is a unit square; the rock sits at the bottom, the head rises.

let sim = { drop: -1, pts: null, parent: null, born: null, rock: [0.5, 0.94] };

function grown(drop) {
  if (sim.drop === drop.n) return sim;
  const rnd = prng((0xc04a1 ^ (drop.n * 3266489917)) >>> 0);

  // the rock: a short arc of seed particles at the bottom
  const rockX = 0.5 + (rnd() - 0.5) * 0.14;
  const rockY = 0.95;
  const pts = [];      // settled particles
  const parent = [];   // who each stuck to (-1: the rock)
  const born = [];     // the order it settled (0..1 of the growth)
  const seedN = 5;
  for (let i = 0; i < seedN; i++) {
    const a = (i / (seedN - 1) - 0.5) * 0.1;
    pts.push(rockX + a, rockY - Math.abs(a) * 0.5);
    parent.push(i > 0 ? i - 1 : -1);
    born.push(0);
  }

  // a spatial hash of the settled, so a walker knows when it has landed
  const CELL = 0.012;
  const hash = new Map();
  const key = (x, y) => Math.floor(x / CELL) * 8192 + Math.floor(y / CELL);
  const settle = (x, y, par) => {
    pts.push(x, y); parent.push(par); born.push((pts.length - seedN) / (CLUSTER_MAX - seedN));
    const k = key(x, y);
    let a = hash.get(k);
    if (!a) hash.set(k, a = []);
    a.push(pts.length / 2 - 1 | 0);   // the particle's index
  };
  // settle the seeds first
  const idx0 = [];
  for (let i = 0; i < seedN; i++) idx0.push(i);
  // register seeds in the hash
  for (let i = 0; i < seedN; i++) {
    const k = key(pts[2 * i], pts[2 * i + 1]);
    let a = hash.get(k);
    if (!a) hash.set(k, a = []);
    a.push(i);
  }
  const near = (x, y, r) => {
    const c = Math.ceil(r / CELL);
    const gx = Math.floor(x / CELL), gy = Math.floor(y / CELL);
    let best = -1, bestD = r * r;
    for (let dy = -c; dy <= c; dy++) for (let dx = -c; dx <= c; dx++) {
      const a = hash.get((gx + dx) * 8192 + (gy + dy));
      if (!a) continue;
      for (const pi of a) {
        const ddx = pts[2 * pi] - x, ddy = pts[2 * pi + 1] - y;
        const d2 = ddx * ddx + ddy * ddy;
        if (d2 < bestD) { bestD = d2; best = pi; }
      }
    }
    return best;
  };

  // the walkers: a school that drifts in from a ring around the head
  const walkers = [];
  const spawn = (w2) => {
    // spawn on a ring around the cluster's heart, biased to the open water above
    const heart = 0.32;
    const a = rnd() * TAU;
    const rr = heart + 0.06 + rnd() * 0.1;
    w2.x = rockX + Math.cos(a) * rr;
    w2.y = rockY - Math.abs(Math.sin(a)) * rr * 1.15;   // never from below the rock
    if (w2.y > 0.98) w2.y = 0.98;
  };
  for (let i = 0; i < WALKERS; i++) { const w2 = { x: 0, y: 0 }; spawn(w2); walkers.push(w2); }

  const step = 0.006, stickR = 0.011;
  let guard = 0;
  while (pts.length / 2 < CLUSTER_MAX && guard++ < 400000) {
    for (const w2 of walkers) {
      w2.x += (rnd() - 0.5) * 2 * step;
      w2.y += (rnd() - 0.5) * 2 * step + 0.0009;   // a faint draw down toward the rock
      // keep off the floor and in the frame
      if (w2.y > 0.99 || w2.x < 0.01 || w2.x > 0.99 || w2.y < 0.01) { spawn(w2); continue; }
      const hit = near(w2.x, w2.y, stickR);
      if (hit >= 0) {
        // stick just off the particle it touched
        const hx = pts[2 * hit], hy = pts[2 * hit + 1];
        const d = Math.max(1e-6, Math.hypot(w2.x - hx, w2.y - hy));
        const sx = hx + (w2.x - hx) / d * stickR * 0.92;
        const sy = hy + (w2.y - hy) / d * stickR * 0.92;
        settle(sx, sy, hit);
        spawn(w2);
        if (pts.length / 2 >= CLUSTER_MAX) break;
      }
    }
  }

  sim = { drop: drop.n, pts: new Float32Array(pts), parent: new Int32Array(parent), born: new Float32Array(born), rock: [rockX, rockY] };
  return sim;
}

export default {
  name: "dead-lsys-coral",
  about: "a coral head grown by diffusion-limited aggregation: walkers drift in and stick, so the colony reaches out in dendrites; the bass sends the walkers, the highs light the growing tips, a drop seeds a new head",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const s = grown(d);

    ctx.clearRect(0, 0, w, h);

    const N = s.pts.length / 2;
    const GROW = 16;
    const frac = Math.min(1, d.age / GROW);
    const shown = Math.max(5, Math.floor(N * frac));
    const ink = 0.5 + 0.5 * c.full;

    ctx.globalCompositeOperation = "lighter";

    const S = Math.min(w, h) * 1.06;
    const ox = (w - S) / 2, oy = (h - S) / 2 + h * 0.02;
    const X = (u) => ox + u * S, Y = (v) => oy + v * S;

    // the colony's skeleton: each particle joined to the one it landed on.
    // The newest reach brightest — the living growth front — the oldest settle.
    ctx.lineCap = "round";
    // three age bands, each one batched path
    const edge = shown - Math.min(300, shown * 0.1);   // the growing front
    for (let band = 0; band < 3; band++) {
      const alpha = [0.16, 0.34, 0.6][band] * ink;
      ctx.strokeStyle = `rgba(255,251,244,${alpha})`;
      ctx.lineWidth = Math.max(0.5, S * [0.0013, 0.0016, 0.0021][band]);
      ctx.beginPath();
      let any = false;
      for (let i = 5; i < shown; i++) {
        const p = s.parent[i];
        if (p < 0) continue;
        const isFront = i >= edge;
        const wantBand = isFront ? 2 : (s.born[i] < 0.45 ? 0 : 1);
        if (wantBand !== band) continue;
        ctx.moveTo(X(s.pts[2 * p]), Y(s.pts[2 * p + 1]));
        ctx.lineTo(X(s.pts[2 * i]), Y(s.pts[2 * i + 1]));
        any = true;
      }
      if (any) ctx.stroke();
    }

    // the polyps: a point of light at each settled particle, the new ones lit
    // by the highs
    ctx.fillStyle = `rgba(255,253,248,${0.28 * ink})`;
    ctx.beginPath();
    const r0 = Math.max(0.6, S * 0.0016);
    for (let i = 0; i < shown; i++) {
      ctx.moveTo(X(s.pts[2 * i]) + r0, Y(s.pts[2 * i + 1]));
      ctx.arc(X(s.pts[2 * i]), Y(s.pts[2 * i + 1]), r0, 0, TAU);
    }
    ctx.fill();
    if (c.high > 0.15 && edge < shown) {
      ctx.fillStyle = `rgba(255,255,250,${0.5 * c.high * ink})`;
      ctx.beginPath();
      const rr = Math.max(0.8, S * 0.0024);
      for (let i = Math.floor(edge); i < shown; i++) {
        ctx.moveTo(X(s.pts[2 * i]) + rr, Y(s.pts[2 * i + 1]));
        ctx.arc(X(s.pts[2 * i]), Y(s.pts[2 * i + 1]), rr, 0, TAU);
      }
      ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
