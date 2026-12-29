// dead-solid-greatstella — the great stellated dodecahedron, a star of twenty tips.
//
// The final stellation of the dodecahedron, the last of the four
// Kepler-Poinsot solids: twenty vertices, thirty edges, twelve pentagram
// faces. Its vertices are the dodecahedron's, but each is joined not to its
// nearest neighbours but across the solid to three at the pentagram diagonal
// 2φ, so the wire is one great star of twenty points. The lows turn it, the
// mids rock it, the beat flashes its tips, and a drop breathes the whole
// star in and out. Light on nothing: only the star's edges and tips.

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

const GREAT = wire([
  [1, 1, 1], [1, 1, -1], [1, -1, 1], [1, -1, -1],
  [-1, 1, 1], [-1, 1, -1], [-1, -1, 1], [-1, -1, -1],
  [0, 1 / PHI, PHI], [0, 1 / PHI, -PHI], [0, -1 / PHI, PHI], [0, -1 / PHI, -PHI],
  [1 / PHI, PHI, 0], [1 / PHI, -PHI, 0], [-1 / PHI, PHI, 0], [-1 / PHI, -PHI, 0],
  [PHI, 0, 1 / PHI], [PHI, 0, -1 / PHI], [-PHI, 0, 1 / PHI], [-PHI, 0, -1 / PHI],
], 2 * PHI);

const F = 4.0;
const px = new Float32Array(GREAT.n * 3);

function spin(cx, cy, S, cosYaw, sinYaw, cosPitch, sinPitch, scale) {
  for (let i = 0; i < GREAT.n; i++) {
    const x = GREAT.verts[i * 3], y = GREAT.verts[i * 3 + 1], z = GREAT.verts[i * 3 + 2];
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
  ctx.lineWidth = 3.0;
  ctx.stroke();

  const buckets = [[], [], []];
  for (let k = 0; k < edges.length; k += 2) {
    const a = edges[k], b = edges[k + 1];
    const depth = (px[a * 3 + 2] + px[b * 3 + 2]) * 0.5;
    buckets[depth < 0.4 ? 0 : depth < 0.7 ? 1 : 2].push(a, b);
  }
  const alphas = [0.15, 0.42, 0.9], widths = [0.8, 1.15, 1.7];
  for (let b = 0; b < 3; b++) {
    const list = buckets[b];
    if (!list.length) continue;
    ctx.beginPath();
    for (let k = 0; k < list.length; k += 2) {
      ctx.moveTo(px[list[k] * 3], px[list[k] * 3 + 1]);
      ctx.lineTo(px[list[k + 1] * 3], px[list[k + 1] * 3 + 1]);
    }
    ctx.strokeStyle = `rgba(255,251,245,${alphas[b] * ink})`;
    ctx.lineWidth = widths[b] * (1 + 0.35 * strike);
    ctx.stroke();
  }
}

export default {
  name: "dead-solid-greatstella",
  about: "the great stellated dodecahedron, a star of twenty tips joined across the solid; the lows turn it, the beat flashes its tips, a drop breathes it",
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

    const yaw = t * (0.10 + 0.30 * c.low);
    const pitch = 0.55 + 0.18 * Math.sin(t * 0.06) + 0.1 * c.mid;

    // a drop breathes the star in and out over two beats
    let scale = 1;
    if (d && d.age < 2 * beat) {
      scale = 1 + 0.35 * Math.sin(Math.PI * Math.min(1, d.age / (2 * beat)));
    }

    spin(cx, cy, S, Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch), scale);

    const ink = 0.55 + 0.45 * c.full;
    drawWire(ctx, GREAT.edges, ink, strike);

    // the twenty tips, flashing with the beat
    for (let i = 0; i < GREAT.n; i++) {
      const x = px[i * 3], y = px[i * 3 + 1], depth = px[i * 3 + 2];
      const r = (2.2 + 2.6 * depth) * (1 + 0.6 * strike);
      const a = (0.22 + 0.78 * depth) * ink;
      ctx.fillStyle = `rgba(255,252,246,${Math.min(1, a)})`;
      ctx.beginPath();
      ctx.arc(x, y, r, 0, TAU);
      ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
