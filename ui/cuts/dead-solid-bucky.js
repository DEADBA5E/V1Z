// dead-solid-bucky — the truncated icosahedron, the football's sixty points.
//
// The Archimedean solid everyone knows: sixty vertices, ninety edges, twelve
// pentagons and twenty hexagons. It is the icosahedron with each of its
// thirty edges cut into thirds, the two cut-points of every edge becoming a
// vertex. The module does exactly that cut, then joins each vertex to its
// three neighbours. The full band turns it, the beat re-brightens it, and a
// drop swells the whole cage and lights its sixty vertices. Light on
// nothing: only the edges and the vertices are drawn.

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

// build the truncated icosahedron from the icosahedron's edges, cut in thirds
function buildBucky() {
  const ico = [
    [0, 1, PHI], [0, 1, -PHI], [0, -1, PHI], [0, -1, -PHI],
    [1, PHI, 0], [1, -PHI, 0], [-1, PHI, 0], [-1, -PHI, 0],
    [PHI, 0, 1], [PHI, 0, -1], [-PHI, 0, 1], [-PHI, 0, -1],
  ];
  const pts = [];
  const key = (p) => p.map((x) => x.toFixed(6)).join(",");
  const seen = new Set();
  for (let i = 0; i < ico.length; i++) for (let j = i + 1; j < ico.length; j++) {
    const d = Math.hypot(ico[i][0] - ico[j][0], ico[i][1] - ico[j][1], ico[i][2] - ico[j][2]);
    if (Math.abs(d - 2) < 1e-5) {
      for (const tt of [1 / 3, 2 / 3]) {
        const p = [ico[i][0] + (ico[j][0] - ico[i][0]) * tt, ico[i][1] + (ico[j][1] - ico[i][1]) * tt, ico[i][2] + (ico[j][2] - ico[i][2]) * tt];
        const k = key(p);
        if (!seen.has(k)) { seen.add(k); pts.push(p); }
      }
    }
  }
  // the edge length is the smallest distance between the sixty points
  let min = Infinity;
  for (let i = 0; i < pts.length; i++) for (let j = i + 1; j < pts.length; j++) {
    const d = Math.hypot(pts[i][0] - pts[j][0], pts[i][1] - pts[j][1], pts[i][2] - pts[j][2]);
    if (d < min && d > 1e-9) min = d;
  }
  const verts = new Float32Array(pts.length * 3);
  for (let i = 0; i < pts.length; i++) {
    const r = Math.hypot(pts[i][0], pts[i][1], pts[i][2]);
    verts[i * 3] = pts[i][0] / r; verts[i * 3 + 1] = pts[i][1] / r; verts[i * 3 + 2] = pts[i][2] / r;
  }
  const edges = [];
  for (let i = 0; i < pts.length; i++) for (let j = i + 1; j < pts.length; j++) {
    const d = Math.hypot(pts[i][0] - pts[j][0], pts[i][1] - pts[j][1], pts[i][2] - pts[j][2]);
    if (Math.abs(d - min) < 1e-5) edges.push(i, j);
  }
  return { verts, edges: new Int32Array(edges), n: pts.length };
}

const BUCKY = buildBucky();
const F = 4.0;
const px = new Float32Array(BUCKY.n * 3);

function spin(cx, cy, S, cosYaw, sinYaw, cosPitch, sinPitch, scale) {
  for (let i = 0; i < BUCKY.n; i++) {
    const x = BUCKY.verts[i * 3], y = BUCKY.verts[i * 3 + 1], z = BUCKY.verts[i * 3 + 2];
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
  const glow = 0.08 + 0.08 * strike + 0.25 * boost;
  ctx.beginPath();
  for (let k = 0; k < edges.length; k += 2) {
    ctx.moveTo(px[edges[k] * 3], px[edges[k] * 3 + 1]);
    ctx.lineTo(px[edges[k + 1] * 3], px[edges[k + 1] * 3 + 1]);
  }
  ctx.strokeStyle = `rgba(255,250,240,${Math.min(1, glow)})`;
  ctx.lineWidth = 2.6 * (1 + 0.5 * boost);
  ctx.stroke();

  const buckets = [[], [], []];
  for (let k = 0; k < edges.length; k += 2) {
    const a = edges[k], b = edges[k + 1];
    const depth = (px[a * 3 + 2] + px[b * 3 + 2]) * 0.5;
    buckets[depth < 0.4 ? 0 : depth < 0.7 ? 1 : 2].push(a, b);
  }
  const alphas = [0.14, 0.4, 0.88], widths = [0.7, 1.0, 1.5];
  for (let b = 0; b < 3; b++) {
    const list = buckets[b];
    if (!list.length) continue;
    ctx.beginPath();
    for (let k = 0; k < list.length; k += 2) {
      ctx.moveTo(px[list[k] * 3], px[list[k] * 3 + 1]);
      ctx.lineTo(px[list[k + 1] * 3], px[list[k + 1] * 3 + 1]);
    }
    ctx.strokeStyle = `rgba(255,251,245,${Math.min(1, alphas[b] * ink * (1 + boost))})`;
    ctx.lineWidth = widths[b] * (1 + 0.35 * strike);
    ctx.stroke();
  }
}

export default {
  name: "dead-solid-bucky",
  about: "the truncated icosahedron, the football's sixty points: ninety edges of hexagons and pentagons, turned by the full band, its vertices lit by a drop",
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

    const yaw = t * (0.12 + 0.34 * c.full);
    const pitch = 0.36 + 0.14 * Math.sin(t * 0.07) + 0.1 * c.mid;

    // a drop swells the cage and lights its vertices, then it settles
    let scale = 1, boost = 0;
    if (d && d.age < beat) {
      boost = Math.pow(1 - d.age / beat, 2);
      scale = 1 + 0.4 * boost;
    }

    spin(cx, cy, S, Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch), scale);

    const ink = 0.55 + 0.45 * c.full;
    drawWire(ctx, BUCKY.edges, ink, strike, boost);

    // the sixty vertices as fine points, lit by the beat and the drop
    for (let i = 0; i < BUCKY.n; i++) {
      const x = px[i * 3], y = px[i * 3 + 1], depth = px[i * 3 + 2];
      const a = (0.2 + 0.8 * depth) * (0.35 + 0.65 * (0.5 + 0.5 * strike) + 0.8 * boost);
      ctx.fillStyle = `rgba(255,252,246,${Math.min(1, a)})`;
      ctx.beginPath();
      ctx.arc(x, y, 1.1 + 1.2 * depth + 1.5 * boost, 0, TAU);
      ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
