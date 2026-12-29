// dead-hyper-cell600 — the 600-cell: 120 corners, 720 edges, 600 tetrahedra.
//
// The 120 corners are the binary icosahedral group itself — the unit
// quaternions that turn the icosahedron into itself — so the figure is a
// regular polytope whose vertices are a group. Seven hundred and twenty edges
// join nearest corners. In double rotation the bass and the highs turn its two
// planes, and the whole lattice of light drifts and re-forms; every corner
// travels its own Hopf circle. Near edges burn brighter than far ones; the
// beat brightens the lattice and a drop spins it through the pole.

const TAU = Math.PI * 2;
const PHI = (1 + Math.sqrt(5)) / 2;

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

const mulQ = (a, b) => [
  a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
  a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
  a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
  a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
];
const dot4 = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
const unit4 = (a) => { const n = Math.hypot(a[0], a[1], a[2], a[3]) || 1; return [a[0] / n, a[1] / n, a[2] / n, a[3] / n]; };
const V = (function () {
  const gens = [[0.5, 0.5, 0.5, 0.5], [PHI / 2, 1 / (2 * PHI), 0.5, 0]];
  const seen = [[1, 0, 0, 0]];
  const have = (p) => seen.some((q) => dot4(p, q) > 1 - 1e-7);
  for (let r = 0; r < seen.length && seen.length < 2000; r++) for (const g of gens) { const p = unit4(mulQ(seen[r], g)); if (!have(p)) seen.push(p); }
  return seen;
})();
const E = (function () {
  let min = Infinity;
  for (let i = 0; i < V.length; i++) for (let j = i + 1; j < V.length; j++) { const d = Math.sqrt(2 - 2 * dot4(V[i], V[j])); if (d > 1e-9 && d < min) min = d; }
  const e = [];
  for (let i = 0; i < V.length; i++) for (let j = i + 1; j < V.length; j++) { const d = Math.sqrt(2 - 2 * dot4(V[i], V[j])); if (d <= min * (1 + 1e-5)) e.push([i, j]); }
  return e;
})();

const BUCKETS = 6;
let last = -1, angA = 0, angB = 0;
const sx = new Float32Array(V.length), sy = new Float32Array(V.length), dz = new Float32Array(V.length);

export default {
  name: "dead-hyper-cell600",
  about: "the 600-cell: 120 corners that are the binary icosahedral group, 720 edges, 600 tetrahedra, turned in two planes by the bass and the highs",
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
      angA += dt * (0.28 + 0.95 * c.low + kick * 5);
      angB += dt * (0.28 + 0.95 * c.high + kick * 5);
    }
    last = t;

    const D = 2.6 - (d && d.age < 2 * beat ? 0.5 * Math.pow(1 - d.age / (2 * beat), 2) : 0);
    const tilt = 0.42 + 0.1 * c.mid;
    const ca = Math.cos(angA), sa = Math.sin(angA), cb = Math.cos(angB), sb = Math.sin(angB);
    const ct = Math.cos(tilt), st = Math.sin(tilt);
    const scale = Math.min(w, h) * 0.38;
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

    const paths = Array.from({ length: BUCKETS }, () => []);
    for (const [a, b] of E) {
      const dmid = (dz[a] + dz[b]) / 2;
      let k = Math.floor((dmid - zmin) / span * BUCKETS);
      if (k < 0) k = 0; else if (k >= BUCKETS) k = BUCKETS - 1;
      paths[k].push(sx[a], sy[a], sx[b], sy[b]);
    }
    for (let k = 0; k < BUCKETS; k++) {
      const seg = paths[k];
      if (!seg.length) continue;
      const depth = (k + 0.5) / BUCKETS;
      const alpha = 0.06 + 0.36 * depth * depth + 0.08 * strike;
      ctx.strokeStyle = `rgba(255,250,242,${alpha})`;
      ctx.lineWidth = 0.55 + 0.7 * depth + 0.3 * strike;
      ctx.beginPath();
      for (let p = 0; p < seg.length; p += 4) { ctx.moveTo(cx + seg[p] * scale, cy - seg[p + 1] * scale); ctx.lineTo(cx + seg[p + 2] * scale, cy - seg[p + 3] * scale); }
      ctx.stroke();
    }

    for (let i = 0; i < V.length; i++) {
      const depth = (dz[i] - zmin) / span;
      const alpha = 0.15 + 0.45 * depth + 0.2 * strike;
      ctx.fillStyle = `rgba(255,252,248,${Math.min(1, alpha)})`;
      ctx.beginPath();
      ctx.arc(cx + sx[i] * scale, cy - sy[i] * scale, 0.8 + 1.3 * depth + 1.0 * strike, 0, TAU);
      ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
