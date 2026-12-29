// dead-solid-dome — a geodesic dome, the icosahedron's triangles sub-divided.
//
// Fuller's class-I geodesic dome: each of the icosahedron's twenty faces is
// cut into a triangular grid of frequency three, and every new point is
// pushed out to the sphere — ninety-two vertices and two hundred and seventy
// edges, an all-triangle cage. The module finds the icosahedron's faces,
// sub-divides each, and keeps the grid's edges. It turns slowly, the beat
// re-brightens it, and a drop makes the dome bloom: the whole cage swells
// and its vertices flare, then it settles. Light on nothing: only the
// triangles' edges.

const TAU = Math.PI * 2, PHI = (1 + Math.sqrt(5)) / 2;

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

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

function buildDome(freq) {
  const ico = [
    [0, 1, PHI], [0, 1, -PHI], [0, -1, PHI], [0, -1, -PHI],
    [1, PHI, 0], [1, -PHI, 0], [-1, PHI, 0], [-1, -PHI, 0],
    [PHI, 0, 1], [PHI, 0, -1], [-PHI, 0, 1], [-PHI, 0, -1],
  ];
  const faces = [];
  for (let i = 0; i < ico.length; i++) for (let j = i + 1; j < ico.length; j++) for (let k = j + 1; k < ico.length; k++) {
    const d = (a, b) => Math.hypot(ico[a][0] - ico[b][0], ico[a][1] - ico[b][1], ico[a][2] - ico[b][2]);
    if (Math.abs(d(i, j) - 2) < 1e-5 && Math.abs(d(j, k) - 2) < 1e-5 && Math.abs(d(i, k) - 2) < 1e-5) faces.push([i, j, k]);
  }
  const verts = [];
  const seen = new Map();
  const add = (p) => {
    const r = Math.hypot(p[0], p[1], p[2]);
    const q = [p[0] / r, p[1] / r, p[2] / r];
    const key = q.map((x) => x.toFixed(6)).join(",");
    if (seen.has(key)) return seen.get(key);
    seen.set(key, verts.length);
    verts.push(q);
    return verts.length - 1;
  };
  const edgeSet = new Set();
  const addEdge = (a, b) => { edgeSet.add(a < b ? a + "," + b : b + "," + a); };
  for (const [fi, fj, fk] of faces) {
    const A = ico[fi], B = ico[fj], C = ico[fk];
    const idx = {};
    for (let i = 0; i <= freq; i++) for (let j = 0; j <= freq - i; j++) {
      const k = freq - i - j;
      idx[i + "," + j] = add([(i * A[0] + j * B[0] + k * C[0]) / freq, (i * A[1] + j * B[1] + k * C[1]) / freq, (i * A[2] + j * B[2] + k * C[2]) / freq]);
    }
    for (let i = 0; i < freq; i++) for (let j = 0; j < freq - i; j++) {
      const a = idx[i + "," + j], b = idx[(i + 1) + "," + j], c = idx[i + "," + (j + 1)];
      addEdge(a, b); addEdge(a, c); addEdge(b, c);
      if (i + j + 2 <= freq) { const dd = idx[(i + 1) + "," + (j + 1)]; addEdge(b, dd); addEdge(c, dd); }
    }
  }
  const flat = new Float32Array(verts.length * 3);
  for (let i = 0; i < verts.length; i++) { flat[i * 3] = verts[i][0]; flat[i * 3 + 1] = verts[i][1]; flat[i * 3 + 2] = verts[i][2]; }
  const edges = new Int32Array(edgeSet.size * 2);
  let m = 0;
  for (const s of edgeSet) { const [a, b] = s.split(",").map(Number); edges[m++] = a; edges[m++] = b; }
  return { verts: flat, edges, n: verts.length };
}

const DOME = buildDome(3);
const F = 4.0;
const px = new Float32Array(DOME.n * 3);

function spin(cx, cy, S, cosYaw, sinYaw, cosPitch, sinPitch, scale) {
  for (let i = 0; i < DOME.n; i++) {
    const x = DOME.verts[i * 3], y = DOME.verts[i * 3 + 1], z = DOME.verts[i * 3 + 2];
    const x1 = x * cosYaw + z * sinYaw;
    const z1 = -x * sinYaw + z * cosYaw;
    const y1 = y * cosPitch - z1 * sinPitch;
    const z2 = y * sinPitch + z1 * cosPitch;
    const sx = x1 * scale, sy = y1 * scale, sz = z2 * scale;
    const p = F / (F - sz);
    px[i * 3] = cx + sx * S * p;
    px[i * 3 + 1] = cy - sy * S * p;
    px[i * 3 + 2] = (sz + 1) * 0.5;
  }
}

export default {
  name: "dead-solid-dome",
  about: "a geodesic dome, the icosahedron's faces cut into a triangular grid of frequency three and pushed to the sphere; a drop makes it bloom",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.38;

    const yaw = t * (0.07 + 0.18 * c.mid);
    const pitch = 0.35 + 0.12 * Math.sin(t * 0.05) + 0.08 * c.low;

    // a drop makes the dome bloom, then it settles
    let scale = 1, boost = 0;
    if (d && d.age < beat) {
      boost = Math.pow(1 - d.age / beat, 2);
      scale = 1 + 0.35 * boost;
    }

    spin(cx, cy, S, Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch), scale);

    const ink = 0.55 + 0.45 * c.full;

    // the cage is dense, so one thin halo and three depth buckets
    ctx.beginPath();
    for (let k = 0; k < DOME.edges.length; k += 2) {
      ctx.moveTo(px[DOME.edges[k] * 3], px[DOME.edges[k] * 3 + 1]);
      ctx.lineTo(px[DOME.edges[k + 1] * 3], px[DOME.edges[k + 1] * 3 + 1]);
    }
    ctx.strokeStyle = `rgba(255,250,240,${0.07 + 0.07 * strike + 0.2 * boost})`;
    ctx.lineWidth = 2.4 * (1 + 0.4 * boost);
    ctx.stroke();

    const buckets = [[], [], []];
    for (let k = 0; k < DOME.edges.length; k += 2) {
      const a = DOME.edges[k], b = DOME.edges[k + 1];
      const depth = (px[a * 3 + 2] + px[b * 3 + 2]) * 0.5;
      buckets[depth < 0.4 ? 0 : depth < 0.7 ? 1 : 2].push(a, b);
    }
    const alphas = [0.12, 0.36, 0.8], widths = [0.6, 0.85, 1.25];
    for (let b = 0; b < 3; b++) {
      const list = buckets[b];
      if (!list.length) continue;
      ctx.beginPath();
      for (let k = 0; k < list.length; k += 2) {
        ctx.moveTo(px[list[k] * 3], px[list[k] * 3 + 1]);
        ctx.lineTo(px[list[k + 1] * 3], px[list[k + 1] * 3 + 1]);
      }
      ctx.strokeStyle = `rgba(255,251,245,${Math.min(1, alphas[b] * ink * (1 + boost))})`;
      ctx.lineWidth = widths[b] * (1 + 0.3 * strike);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
