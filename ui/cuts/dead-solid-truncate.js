// dead-solid-truncate — the cube cut to its dual, the octahedron, and back.
//
// The truncation sequence: cut each edge of a solid at a fraction u from its
// ends. At u = 0 the cube; as u grows the corners are cut to triangles and
// the squares to octagons; at u = ½ the octagons have shrunk to squares and
// the figure is the cuboctahedron. Past that the same cut, run on the
// octahedron, carries it the rest of the way to the octahedron. The module
// builds the cube and octahedron, pre-cuts their edge graphs, and each frame
// places the 24 cut-points at the fraction the music asks: the lows cut the
// cube, the highs cut the octahedron, a slow drift walks the sequence, and a
// drop sweeps the whole thing cube to octahedron and back. Light on nothing:
// only the edges.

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

// the cube and the octahedron, with their faces in cyclic order
const CUBE_V = [
  [1, 1, 1], [1, 1, -1], [1, -1, 1], [1, -1, -1],
  [-1, 1, 1], [-1, 1, -1], [-1, -1, 1], [-1, -1, -1],
];
function cubeFaces() {
  const faces = [];
  for (const ax of [0, 1, 2]) for (const s of [1, -1]) {
    let fi = [];
    for (let i = 0; i < CUBE_V.length; i++) if (Math.abs(CUBE_V[i][ax] - s) < 1e-9) fi.push(i);
    const o1 = (ax + 1) % 3, o2 = (ax + 2) % 3;
    fi.sort((a, b) => Math.atan2(CUBE_V[a][o2], CUBE_V[a][o1]) - Math.atan2(CUBE_V[b][o2], CUBE_V[b][o1]));
    faces.push(fi);
  }
  return faces;
}
const OCTA_V = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
function octaFaces() {
  const faces = [];
  for (const sx of [1, -1]) for (const sy of [1, -1]) for (const sz of [1, -1]) {
    faces.push([
      OCTA_V.findIndex((p) => Math.abs(p[0] - sx) < 1e-9),
      OCTA_V.findIndex((p) => Math.abs(p[1] - sy) < 1e-9),
      OCTA_V.findIndex((p) => Math.abs(p[2] - sz) < 1e-9),
    ]);
  }
  return faces;
}

// pre-cut a solid: normalized vertices, parent edges, and the truncated graph
function truncate(rawV, faces) {
  const verts = rawV.map((p) => { const r = Math.hypot(p[0], p[1], p[2]); return [p[0] / r, p[1] / r, p[2] / r]; });
  const edges = [], eset = new Set();
  const ek = (a, b) => (a < b ? a + "," + b : b + "," + a);
  for (const f of faces) for (let i = 0; i < f.length; i++) {
    const a = f[i], b = f[(i + 1) % f.length], k = ek(a, b);
    if (!eset.has(k)) { eset.add(k); edges.push([a, b]); }
  }
  const headOf = new Map();
  for (let e = 0; e < edges.length; e++) {
    headOf.set(edges[e][0] + "," + edges[e][1], 2 * e);
    headOf.set(edges[e][1] + "," + edges[e][0], 2 * e + 1);
  }
  const E = [], eset2 = new Set();
  const addE = (x, y) => { const k = ek(x, y); if (!eset2.has(k)) { eset2.add(k); E.push([x, y]); } };
  for (let e = 0; e < edges.length; e++) addE(2 * e, 2 * e + 1);
  for (const f of faces) for (let i = 0; i < f.length; i++) {
    const a = f[i], b = f[(i + 1) % f.length], p = f[(i - 1 + f.length) % f.length];
    addE(headOf.get(a + "," + b), headOf.get(p + "," + a));
  }
  return { verts, edges, E, n: edges.length * 2 };
}

const CUBE = truncate(CUBE_V, cubeFaces());
const OCTA = truncate(OCTA_V, octaFaces());

const F = 4.0;
const v24 = new Float32Array(24 * 3);
const px = new Float32Array(24 * 3);

// place the 24 cut-points of a pre-cut solid at fraction u, then project
function place(T, u, cx, cy, S, cosYaw, sinYaw, cosPitch, sinPitch) {
  for (let e = 0; e < T.edges.length; e++) {
    const a = T.edges[e][0], b = T.edges[e][1];
    const ax = T.verts[a][0], ay = T.verts[a][1], az = T.verts[a][2];
    const bx = T.verts[b][0], by = T.verts[b][1], bz = T.verts[b][2];
    for (let s = 0; s < 2; s++) {
      const tt = s === 0 ? u : 1 - u;
      const x = ax + (bx - ax) * tt, y = ay + (by - ay) * tt, z = az + (bz - az) * tt;
      const x1 = x * cosYaw + z * sinYaw;
      const z1 = -x * sinYaw + z * cosYaw;
      const y1 = y * cosPitch - z1 * sinPitch;
      const z2 = y * sinPitch + z1 * cosPitch;
      const p = F / (F - z2);
      const idx = e * 2 + s;
      px[idx * 3] = cx + x1 * S * p;
      px[idx * 3 + 1] = cy - y1 * S * p;
      px[idx * 3 + 2] = (z2 + 1) * 0.5;
    }
  }
}

function drawWire(ctx, E, ink, strike) {
  const glow = 0.08 + 0.08 * strike;
  ctx.beginPath();
  for (const [a, b] of E) {
    ctx.moveTo(px[a * 3], px[a * 3 + 1]);
    ctx.lineTo(px[b * 3], px[b * 3 + 1]);
  }
  ctx.strokeStyle = `rgba(255,250,240,${glow})`;
  ctx.lineWidth = 3.0;
  ctx.stroke();

  const buckets = [[], [], []];
  for (const [a, b] of E) {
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
    ctx.strokeStyle = `rgba(255,251,245,${alphas[b] * ink})`;
    ctx.lineWidth = widths[b] * (1 + 0.4 * strike);
    ctx.stroke();
  }
}

export default {
  name: "dead-solid-truncate",
  about: "the truncation sequence: the cube cut to the cuboctahedron and on to the octahedron; the lows cut the cube, the highs cut the octahedron, a drop sweeps the whole sequence",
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

    const yaw = t * (0.18 + 0.3 * c.full);
    const pitch = 0.4 + 0.15 * Math.sin(t * 0.09);

    // the music picks the cut: lows keep the cube, highs cut to the octahedron,
    // a slow drift walks the sequence, a drop sweeps the whole thing
    let m;
    if (d && d.age < 1.5 * beat) {
      m = 0.5 + 0.5 * Math.sin(TAU * (d.age / (1.5 * beat)) - Math.PI / 2);
    } else {
      m = 0.5 + 0.45 * (c.high - c.low) + 0.12 * Math.sin(t * 0.35);
    }
    m = Math.max(0, Math.min(1, m));

    const cosYaw = Math.cos(yaw), sinYaw = Math.sin(yaw);
    const cosPitch = Math.cos(pitch), sinPitch = Math.sin(pitch);

    if (m < 0.5) {
      place(CUBE, m, cx, cy, S, cosYaw, sinYaw, cosPitch, sinPitch);
      drawWire(ctx, CUBE.E, 0.55 + 0.45 * c.full, strike);
    } else {
      place(OCTA, 1 - m, cx, cy, S, cosYaw, sinYaw, cosPitch, sinPitch);
      drawWire(ctx, OCTA.E, 0.55 + 0.45 * c.full, strike);
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
