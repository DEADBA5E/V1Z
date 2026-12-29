// dead-solid-fivecubes — the compound of five cubes, one lit by each beat.
//
// Five cubes share the dodecahedron's twenty vertices: each vertex belongs
// to two cubes, each of the sixty edges to exactly one, and the five turn
// through one another in the icosahedral arrangement. The module builds the
// dodecahedron's vertices and joins every pair at distance 2 (the cube's
// edge) — that is the compound — and carries, per edge, which cube it
// belongs to. The beat lights the cubes one by one in turn; a drop sends a
// wave of light round all five before they settle. Light on nothing: only
// the sixty edges.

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

// the dodecahedron's twenty vertices, and the sixty cube-edges with their cube
const RAW = [
  [1, 1, 1], [1, 1, -1], [1, -1, 1], [1, -1, -1],
  [-1, 1, 1], [-1, 1, -1], [-1, -1, 1], [-1, -1, -1],
  [0, 1 / PHI, PHI], [0, 1 / PHI, -PHI], [0, -1 / PHI, PHI], [0, -1 / PHI, -PHI],
  [1 / PHI, PHI, 0], [1 / PHI, -PHI, 0], [-1 / PHI, PHI, 0], [-1 / PHI, -PHI, 0],
  [PHI, 0, 1 / PHI], [PHI, 0, -1 / PHI], [-PHI, 0, 1 / PHI], [-PHI, 0, -1 / PHI],
];
const EDGE_CUBE = [
  [0, 1, 0], [0, 2, 0], [0, 4, 0], [0, 10, 1], [0, 14, 1], [0, 17, 1],
  [1, 3, 0], [1, 5, 0], [1, 11, 2], [1, 14, 2], [1, 16, 2],
  [2, 3, 0], [2, 6, 0], [2, 8, 3], [2, 15, 3], [2, 17, 3],
  [3, 7, 0], [3, 9, 4], [3, 15, 4], [3, 16, 4],
  [4, 5, 0], [4, 6, 0], [4, 10, 4], [4, 12, 4], [4, 19, 4],
  [5, 7, 0], [5, 11, 3], [5, 12, 3], [5, 18, 3],
  [6, 7, 0], [6, 8, 2], [6, 13, 2], [6, 19, 2],
  [7, 9, 1], [7, 13, 1], [7, 18, 1],
  [8, 12, 3], [8, 14, 2], [8, 16, 2], [8, 18, 3],
  [9, 12, 4], [9, 14, 1], [9, 17, 1], [9, 19, 4],
  [10, 13, 1], [10, 15, 4], [10, 16, 4], [10, 18, 1],
  [11, 13, 2], [11, 15, 3], [11, 17, 3], [11, 19, 2],
  [12, 16, 4], [12, 17, 3],
  [13, 16, 2], [13, 17, 1],
  [14, 18, 1], [14, 19, 2],
  [15, 18, 3], [15, 19, 4],
];

const n = RAW.length;
const verts = new Float32Array(n * 3);
for (let i = 0; i < n; i++) {
  const r = Math.hypot(RAW[i][0], RAW[i][1], RAW[i][2]);
  verts[i * 3] = RAW[i][0] / r; verts[i * 3 + 1] = RAW[i][1] / r; verts[i * 3 + 2] = RAW[i][2] / r;
}
const edges = new Int32Array(EDGE_CUBE.length * 2);
const cubeOf = new Int8Array(EDGE_CUBE.length);
for (let k = 0; k < EDGE_CUBE.length; k++) {
  edges[k * 2] = EDGE_CUBE[k][0];
  edges[k * 2 + 1] = EDGE_CUBE[k][1];
  cubeOf[k] = EDGE_CUBE[k][2];
}

const F = 4.0;
const px = new Float32Array(n * 3);

function spin(cx, cy, S, cosYaw, sinYaw, cosPitch, sinPitch, scale) {
  for (let i = 0; i < n; i++) {
    const x = verts[i * 3], y = verts[i * 3 + 1], z = verts[i * 3 + 2];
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
  name: "dead-solid-fivecubes",
  about: "the compound of five cubes sharing the dodecahedron's vertices: the beat lights the cubes one by one, a drop sends a wave of light round all five",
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

    const yaw = t * (0.12 + 0.28 * c.mid);
    const pitch = 0.4 + 0.14 * Math.sin(t * 0.07) + 0.1 * c.low;

    // which cube each beat lights, and a drop's wave round all five
    const cubeBright = [0.3, 0.3, 0.3, 0.3, 0.3];
    if (d && d.age < 2 * beat) {
      const pos = (d.age / (2 * beat)) * 5;
      for (let k = 0; k < 5; k++) cubeBright[k] = 0.3 + 0.7 * Math.max(0, 1 - Math.abs(pos - k));
    } else if (c.beat >= 0) {
      cubeBright[((c.beat % 5) + 5) % 5] = 1.0;
    }

    spin(cx, cy, S, Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch), 1);

    const ink = 0.55 + 0.45 * c.full;

    // a soft halo under the whole compound
    ctx.beginPath();
    for (let k = 0; k < EDGE_CUBE.length; k++) {
      ctx.moveTo(px[edges[k * 2] * 3], px[edges[k * 2] * 3 + 1]);
      ctx.lineTo(px[edges[k * 2 + 1] * 3], px[edges[k * 2 + 1] * 3 + 1]);
    }
    ctx.strokeStyle = `rgba(255,250,240,${0.08 + 0.08 * strike})`;
    ctx.lineWidth = 3.0;
    ctx.stroke();

    // each cube drawn at its own brightness, in three depth buckets
    const alphas = [0.14, 0.4, 0.85], widths = [0.7, 1.0, 1.5];
    for (let bright = 0; bright < 2; bright++) {
      for (let b = 0; b < 3; b++) {
        ctx.beginPath();
        for (let k = 0; k < EDGE_CUBE.length; k++) {
          const lit = cubeBright[cubeOf[k]] > 0.6 ? 1 : 0;
          if (lit !== bright) continue;
          const a = edges[k * 2], bb = edges[k * 2 + 1];
          const depth = (px[a * 3 + 2] + px[bb * 3 + 2]) * 0.5;
          if ((depth < 0.4 ? 0 : depth < 0.7 ? 1 : 2) !== b) continue;
          ctx.moveTo(px[a * 3], px[a * 3 + 1]);
          ctx.lineTo(px[bb * 3], px[bb * 3 + 1]);
        }
        // the stroke alpha is set even for an empty path; harmless
        const mult = bright ? 1.0 : 0.32;
        ctx.strokeStyle = `rgba(255,251,245,${alphas[b] * ink * mult})`;
        ctx.lineWidth = widths[b] * (1 + 0.35 * strike);
        ctx.stroke();
      }
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
