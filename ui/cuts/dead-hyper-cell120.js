// dead-hyper-cell120 — the 120-cell: 600 corners, 1200 edges, 120 dodecahedra.
//
// The 120-cell is the 600-cell's dual: its 600 corners are the centres of the
// 600-cell's 600 tetrahedra, so the two figures live in each other. Twelve
// hundred edges join corners whose tetrahedra share a face, and the corners
// arrange into twelve rings of ten. Turned in two planes by the bass and the
// highs, projected from the 3-sphere into the frame, it is the densest of the
// regular polytopes — a sphere woven from light. Near threads burn brighter
// than far ones; the beat brightens the weave, a drop spins it through the pole.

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

// the 600-cell's 120 corners, its 720 edges, its 600 tetrahedral cells, and
// the 120-cell's 600 corners as the cells' centres, 1200 edges as shared faces.
const [V, E] = (function () {
  const base = (function () {
    const gens = [[0.5, 0.5, 0.5, 0.5], [PHI / 2, 1 / (2 * PHI), 0.5, 0]];
    const seen = [[1, 0, 0, 0]];
    const have = (p) => seen.some((q) => dot4(p, q) > 1 - 1e-7);
    for (let r = 0; r < seen.length && seen.length < 2000; r++) for (const g of gens) { const p = unit4(mulQ(seen[r], g)); if (!have(p)) seen.push(p); }
    return seen;
  })();
  const n = base.length;
  let min = Infinity;
  for (let i = 0; i < n; i++) for (let j = i + 1; j < n; j++) { const d = Math.sqrt(2 - 2 * dot4(base[i], base[j])); if (d > 1e-9 && d < min) min = d; }
  const adj = Array.from({ length: n }, () => new Set());
  for (let i = 0; i < n; i++) for (let j = i + 1; j < n; j++) { const d = Math.sqrt(2 - 2 * dot4(base[i], base[j])); if (d <= min * (1 + 1e-5)) { adj[i].add(j); adj[j].add(i); } }
  // the tetrahedra: every 4-clique of the edge graph
  const cells = [];
  const cellKey = new Set();
  const key = (a, b, c, d) => [a, b, c, d].sort((x, y) => x - y).join(",");
  for (let a = 0; a < n; a++) {
    const nb = [...adj[a]];
    for (let x = 0; x < nb.length; x++) for (let y = x + 1; y < nb.length; y++) {
      const b = nb[x], c = nb[y];
      if (!adj[b].has(c)) continue;
      for (let z = y + 1; z < nb.length; z++) {
        const d = nb[z];
        if (adj[b].has(d) && adj[c].has(d)) { const k = key(a, b, c, d); if (!cellKey.has(k)) { cellKey.add(k); cells.push([a, b, c, d].sort((p, q) => p - q)); } }
      }
    }
  }
  const centres = cells.map((cell) => {
    const s = [0, 0, 0, 0];
    for (const i of cell) for (let k = 0; k < 4; k++) s[k] += base[i][k];
    return unit4(s);
  });
  // edges of the dual: cells sharing a triangular face
  const faceToCell = new Map();
  const faceKey = (a, b, c) => [a, b, c].sort((x, y) => x - y).join(",");
  cells.forEach((cell, ci) => {
    for (let m = 0; m < 4; m++) {
      const f = faceKey(cell[m], cell[(m + 1) % 4], cell[(m + 2) % 4]);
      let list = faceToCell.get(f);
      if (!list) faceToCell.set(f, list = []);
      list.push(ci);
    }
  });
  const edges = [];
  for (const list of faceToCell.values()) {
    for (let a = 0; a < list.length; a++) for (let b = a + 1; b < list.length; b++) edges.push([list[a], list[b]]);
  }
  return [centres, edges];
})();

const BUCKETS = 6;
let last = -1, angA = 0, angB = 0;
const sx = new Float32Array(V.length), sy = new Float32Array(V.length), dz = new Float32Array(V.length);

export default {
  name: "dead-hyper-cell120",
  about: "the 120-cell, the 600-cell's dual: 600 corners, 1200 edges, 120 dodecahedra in twelve rings of ten — the densest regular polytope, woven from light and turned by the bass and the highs",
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
      angA += dt * (0.26 + 0.9 * c.low + kick * 4.5);
      angB += dt * (0.26 + 0.9 * c.high + kick * 4.5);
    }
    last = t;

    const D = 2.8 - (d && d.age < 2 * beat ? 0.45 * Math.pow(1 - d.age / (2 * beat), 2) : 0);
    const tilt = 0.45 + 0.1 * c.mid;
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
      const alpha = 0.05 + 0.32 * depth * depth + 0.08 * strike;
      ctx.strokeStyle = `rgba(255,250,242,${alpha})`;
      ctx.lineWidth = 0.5 + 0.6 * depth + 0.3 * strike;
      ctx.beginPath();
      for (let p = 0; p < seg.length; p += 4) { ctx.moveTo(cx + seg[p] * scale, cy - seg[p + 1] * scale); ctx.lineTo(cx + seg[p + 2] * scale, cy - seg[p + 3] * scale); }
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
