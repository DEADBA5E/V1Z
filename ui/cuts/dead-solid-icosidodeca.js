// dead-solid-icosidodeca — the icosidodecahedron, thirty edge-midpoints.
//
// The quasiregular Archimedean solid: the thirty midpoints of an
// icosahedron's edges, each joined to its four neighbours, giving twenty
// triangles and twelve pentagons over sixty edges. The module takes the
// icosahedron's vertices, joins every pair at its edge distance, and marks
// the midpoints; those points, pushed onto the sphere, are the solid. It
// turns on a slow, stately tumble the mids carry; the beat re-brightens the
// wire; a drop flares the whole figure white before it settles. Light on
// nothing: only the edges are drawn.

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

function wire(raw, len) {
  const n = raw.length;
  const verts = new Float32Array(n * 3);
  for (let i = 0; i < n; i++) {
    const [x, y, z] = raw[i];
    const r = Math.hypot(x, y, z);
    verts[i * 3] = x / r; verts[i * 3 + 1] = y / r; verts[i * 3 + 2] = z / r;
  }
  const edges = [];
  for (let i = 0; i < n; i++) for (let j = i + 1; j < n; j++) {
    const d = Math.hypot(raw[i][0] - raw[j][0], raw[i][1] - raw[j][1], raw[i][2] - raw[j][2]);
    if (Math.abs(d - len) < 1e-5) edges.push(i, j);
  }
  return { verts, edges: new Int32Array(edges), n };
}

// build the icosidodecahedron from the icosahedron's 30 edge-midpoints
function buildIcosidodeca() {
  const ico = [
    [0, 1, PHI], [0, 1, -PHI], [0, -1, PHI], [0, -1, -PHI],
    [1, PHI, 0], [1, -PHI, 0], [-1, PHI, 0], [-1, -PHI, 0],
    [PHI, 0, 1], [PHI, 0, -1], [-PHI, 0, 1], [-PHI, 0, -1],
  ];
  const mids = [];
  for (let i = 0; i < ico.length; i++) for (let j = i + 1; j < ico.length; j++) {
    const d = Math.hypot(ico[i][0] - ico[j][0], ico[i][1] - ico[j][1], ico[i][2] - ico[j][2]);
    if (Math.abs(d - 2) < 1e-5) mids.push([(ico[i][0] + ico[j][0]) / 2, (ico[i][1] + ico[j][1]) / 2, (ico[i][2] + ico[j][2]) / 2]);
  }
  return wire(mids, 1);
}

const SOLID = buildIcosidodeca();
const F = 4.0;
const px = new Float32Array(SOLID.n * 3);

function spin(cx, cy, S, cosYaw, sinYaw, cosPitch, sinPitch, scale) {
  for (let i = 0; i < SOLID.n; i++) {
    const x = SOLID.verts[i * 3], y = SOLID.verts[i * 3 + 1], z = SOLID.verts[i * 3 + 2];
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

function drawWire(ctx, edges, ink, strike, boost) {
  const glow = 0.09 + 0.09 * strike + 0.3 * boost;
  ctx.beginPath();
  for (let k = 0; k < edges.length; k += 2) {
    ctx.moveTo(px[edges[k] * 3], px[edges[k] * 3 + 1]);
    ctx.lineTo(px[edges[k + 1] * 3], px[edges[k + 1] * 3 + 1]);
  }
  ctx.strokeStyle = `rgba(255,250,240,${Math.min(1, glow)})`;
  ctx.lineWidth = 3.4 * (1 + 0.5 * boost);
  ctx.stroke();

  const buckets = [[], [], []];
  for (let k = 0; k < edges.length; k += 2) {
    const a = edges[k], b = edges[k + 1];
    const depth = (px[a * 3 + 2] + px[b * 3 + 2]) * 0.5;
    buckets[depth < 0.4 ? 0 : depth < 0.7 ? 1 : 2].push(a, b);
  }
  const alphas = [0.16, 0.45, 0.95], widths = [0.8, 1.15, 1.7];
  for (let b = 0; b < 3; b++) {
    const list = buckets[b];
    if (!list.length) continue;
    ctx.beginPath();
    for (let k = 0; k < list.length; k += 2) {
      ctx.moveTo(px[list[k] * 3], px[list[k] * 3 + 1]);
      ctx.lineTo(px[list[k + 1] * 3], px[list[k + 1] * 3 + 1]);
    }
    ctx.strokeStyle = `rgba(255,251,245,${Math.min(1, alphas[b] * ink * (1 + boost))})`;
    ctx.lineWidth = widths[b] * (1 + 0.4 * strike + 0.6 * boost);
    ctx.stroke();
  }
}

export default {
  name: "dead-solid-icosidodeca",
  about: "the icosidodecahedron: thirty edge-midpoints, twenty triangles and twelve pentagons, a stately tumble the mids carry, a drop flares it white",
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

    const yaw = t * (0.08 + 0.22 * c.mid);
    const pitch = 0.30 + 0.12 * Math.sin(t * 0.05) + 0.08 * c.low;

    // a drop flares the figure white, then it settles over one bar
    let boost = 0;
    if (d && d.age < beat) boost = Math.pow(1 - d.age / beat, 2);

    spin(cx, cy, S, Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch), 1);

    const ink = 0.5 + 0.5 * c.full;
    drawWire(ctx, SOLID.edges, ink, strike, boost);

    ctx.globalCompositeOperation = "source-over";
  },
};
