// dead-solid-dodeca — the regular dodecahedron, twelve pentagons turned in space.
//
// The fifth Platonic solid: twenty vertices, thirty edges, twelve pentagonal
// faces. Its vertices are the golden section's own lattice — the eight
// (±1,±1,±1) and the twelve (±φ,0,±1/φ) cycled — and the module joins every
// pair at the dodecahedron's edge distance 2/φ. The wire turns on a slow
// tumble the mids hurry, the beat re-brightens it, and a drop breathes the
// whole solid open and shut. Light on nothing: only the edges are drawn, the
// scene shows through the pentagons.

const TAU = Math.PI * 2, PHI = (1 + Math.sqrt(5)) / 2;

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

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// --- a wireframe solid from raw vertices and an edge length ---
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

const DODECA = wire([
  [1, 1, 1], [1, 1, -1], [1, -1, 1], [1, -1, -1],
  [-1, 1, 1], [-1, 1, -1], [-1, -1, 1], [-1, -1, -1],
  [0, 1 / PHI, PHI], [0, 1 / PHI, -PHI], [0, -1 / PHI, PHI], [0, -1 / PHI, -PHI],
  [1 / PHI, PHI, 0], [1 / PHI, -PHI, 0], [-1 / PHI, PHI, 0], [-1 / PHI, -PHI, 0],
  [PHI, 0, 1 / PHI], [PHI, 0, -1 / PHI], [-PHI, 0, 1 / PHI], [-PHI, 0, -1 / PHI],
], 2 / PHI);

const F = 4.0;
const px = new Float32Array(DODECA.n * 3);

function spin(cx, cy, S, cosYaw, sinYaw, cosPitch, sinPitch, scale) {
  for (let i = 0; i < DODECA.n; i++) {
    const x = DODECA.verts[i * 3], y = DODECA.verts[i * 3 + 1], z = DODECA.verts[i * 3 + 2];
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

function drawWire(ctx, edges, ink, strike) {
  const glow = 0.09 + 0.08 * strike;
  ctx.beginPath();
  for (let k = 0; k < edges.length; k += 2) {
    ctx.moveTo(px[edges[k] * 3], px[edges[k] * 3 + 1]);
    ctx.lineTo(px[edges[k + 1] * 3], px[edges[k + 1] * 3 + 1]);
  }
  ctx.strokeStyle = `rgba(255,250,240,${glow})`;
  ctx.lineWidth = 3.2;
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
    ctx.strokeStyle = `rgba(255,251,245,${alphas[b] * ink})`;
    ctx.lineWidth = widths[b] * (1 + 0.4 * strike);
    ctx.stroke();
  }
}

export default {
  name: "dead-solid-dodeca",
  about: "the dodecahedron: twelve pentagons on the golden-section lattice, a slow tumble the mids hurry, the beat re-brightens, a drop breathes it open",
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

    const yaw = t * (0.10 + 0.30 * c.mid);
    const pitch = 0.34 + 0.12 * Math.sin(t * 0.06) + 0.10 * c.low;

    // a drop breathes the solid open, then it settles over one bar
    let scale = 1;
    if (d && d.age < beat) scale = 1 + 0.5 * Math.pow(1 - d.age / beat, 2);

    spin(cx, cy, S, Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch), scale);

    const ink = 0.55 + 0.45 * c.full;
    drawWire(ctx, DODECA.edges, ink, strike);

    ctx.globalCompositeOperation = "source-over";
  },
};
