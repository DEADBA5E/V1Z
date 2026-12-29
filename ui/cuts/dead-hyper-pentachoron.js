// dead-hyper-pentachoron — the 5-cell, the four-dimensional simplex.
//
// Five corners, all equally far from each other, ten edges: the simplest
// regular polytope there is in four dimensions, five tetrahedra sharing edges.
// It is the 4D cousin of the tetrahedron, and in double rotation the bass and
// the highs turn its two planes so the five points braid around each other.
// Drawn with its five corners big and bright, the near ones white and the far
// ones faint; the beat swells them, a drop spins the figure through the pole.

const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const at = (tt) => { const u = Math.max(0, Math.min(e.full.length - 1, tt * hz)); const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i; return (arr) => arr[i] + (arr[j] - arr[i]) * f; };
  return { beat: b, phase, bar, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// a regular 5-cell on the 3-sphere: five unit vectors with pairwise dot -1/4
const V = [
  [0.790569, -0.456435, -0.322749, -0.25],
  [0, 0.912871, -0.322749, -0.25],
  [0, 0, 0.968246, -0.25],
  [0, 0, 0, 1],
  [-0.790569, -0.456435, -0.322749, -0.25],
];
const E = [];
for (let i = 0; i < 5; i++) for (let j = i + 1; j < 5; j++) E.push([i, j]);

let last = -1, angA = 0, angB = 0;
const sx = new Float32Array(V.length), sy = new Float32Array(V.length), dz = new Float32Array(V.length);

export default {
  name: "dead-hyper-pentachoron",
  about: "the 5-cell, the four-dimensional simplex: five corners all equally far apart, ten edges, the simplest of the regular polytopes, turned in two planes by the bass and the highs",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);

    if (last < 0 || t < last || t - last > 2) { angA = angB = 0; }
    else {
      const dt = t - last;
      let kick = 0;
      if (d && d.age < 2 * beat) kick = Math.pow(1 - d.age / (2 * beat), 2);
      angA += dt * (0.45 + 1.2 * c.low + kick * 7);
      angB += dt * (0.35 + 1.3 * c.high + kick * 9);
    }
    last = t;

    const D = 2.1 - (d && d.age < 2 * beat ? 0.6 * Math.pow(1 - d.age / (2 * beat), 2) : 0);
    const tilt = 0.5 + 0.12 * c.mid;
    const ca = Math.cos(angA), sa = Math.sin(angA), cb = Math.cos(angB), sb = Math.sin(angB);
    const ct = Math.cos(tilt), st = Math.sin(tilt);
    const scale = Math.min(w, h) * 0.40;
    const cx = w / 2, cy = h / 2;

    let zmin = Infinity, zmax = -Infinity;
    for (let i = 0; i < V.length; i++) {
      const v = V[i];
      const x = v[0] * ca - v[1] * sa, y = v[0] * sa + v[1] * ca;
      const z = v[2] * cb - v[3] * sb, ww = v[2] * sb + v[3] * cb;
      const s = D / (D - ww);
      const X = x * s, Y = y * s, Z = z * s;
      const Y2 = Y * ct - Z * st, Z2 = Y * st + Z * ct;
      sx[i] = X; sy[i] = Y2; dz[i] = Z2;
      if (Z2 < zmin) zmin = Z2;
      if (Z2 > zmax) zmax = Z2;
    }
    const span = (zmax - zmin) || 1;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    for (const [a, b] of E) {
      const depth = ((dz[a] + dz[b]) / 2 - zmin) / span;
      const alpha = 0.12 + 0.5 * depth * depth + 0.15 * strike;
      ctx.strokeStyle = `rgba(255,250,242,${alpha})`;
      ctx.lineWidth = 1.0 + 1.6 * depth + 0.6 * strike;
      ctx.beginPath();
      ctx.moveTo(cx + sx[a] * scale, cy - sy[a] * scale);
      ctx.lineTo(cx + sx[b] * scale, cy - sy[b] * scale);
      ctx.stroke();
    }

    for (let i = 0; i < V.length; i++) {
      const depth = (dz[i] - zmin) / span;
      const alpha = 0.4 + 0.5 * depth + 0.35 * strike;
      const rr = 2.0 + 3.4 * depth + 2.6 * strike;
      ctx.fillStyle = `rgba(255,252,248,${Math.min(1, alpha)})`;
      ctx.beginPath();
      ctx.arc(cx + sx[i] * scale, cy - sy[i] * scale, rr, 0, TAU);
      ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
