// dead-bio-radiolaria — a radiolarian's silica shell: a geodesic cage of
// mostly-hexagonal openings, the geometry of Aulonia hexagona. The cage is an
// icosahedron subdivided twice and pushed out onto a sphere, so its openings
// are the triangles of a geodesic dome, with twelve needle-like spines where
// the icosahedron's corners once were — the real way such a lattice tiles a
// sphere (and why a football has twelve pentagons). The shell tumbles; the
// near half of the cage is bright, the far half faint. The lows set its size,
// the mids its tumble, and on a drop the spines bloom outward.

const TAU = Math.PI * 2;

const V0 = (() => {
  const t = (1 + Math.sqrt(5)) / 2;
  const V = [[-1, t, 0], [1, t, 0], [-1, -t, 0], [1, -t, 0], [0, -1, t], [0, 1, t], [0, -1, -t], [0, 1, -t], [t, 0, -1], [t, 0, 1], [-t, 0, -1], [-t, 0, 1]];
  return V.map((v) => { const l = Math.hypot(v[0], v[1], v[2]); return [v[0] / l, v[1] / l, v[2] / l]; });
})();
const F0 = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];

// subdivide triangles twice, normalising each new vertex onto the sphere
const { VERTS, EDGES } = (() => {
  let verts = V0.map((v) => [...v]);
  let faces = F0.map((f) => [...f]);
  const mid = new Map();
  const norm = (v) => { const l = Math.hypot(v[0], v[1], v[2]); return [v[0] / l, v[1] / l, v[2] / l]; };
  const getMid = (a, b) => {
    const key = a < b ? a + "_" + b : b + "_" + a;
    if (!mid.has(key)) {
      const m = norm([(verts[a][0] + verts[b][0]) / 2, (verts[a][1] + verts[b][1]) / 2, (verts[a][2] + verts[b][2]) / 2]);
      mid.set(key, verts.length);
      verts.push(m);
    }
    return mid.get(key);
  };
  for (let level = 0; level < 2; level++) {
    mid.clear();
    const next = [];
    for (const f of faces) {
      const ab = getMid(f[0], f[1]), bc = getMid(f[1], f[2]), ca = getMid(f[2], f[0]);
      next.push([f[0], ab, ca], [f[1], bc, ab], [f[2], ca, bc], [ab, bc, ca]);
    }
    faces = next;
  }
  const edgeSet = new Set();
  for (const f of faces) for (let i = 0; i < 3; i++) {
    const a = f[i], b = f[(i + 1) % 3];
    edgeSet.add(a < b ? a + "_" + b : b + "_" + a);
  }
  const edges = [...edgeSet].map((s) => s.split("_").map(Number));
  return { VERTS: verts, EDGES: edges };
})();
const SPINES = 12; // the icosahedron's own corners

function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, u = Math.max(0, Math.min(e.full.length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-bio-radiolaria",
  about: "a radiolarian shell: a geodesic cage of hexagonal openings (a twice-subdivided icosahedron) tumbling, its twelve spines blooming on a drop",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const Rs = Math.min(w, h) * (0.33 + 0.08 * c.low);
    const beatLen = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);
    const d = lastDrop(r, t);

    // tumble: spin about y, a gentle nod about x
    const thY = t * (0.35 + 0.5 * c.mid);
    const thX = 0.5 + 0.15 * Math.sin(t * 0.13);
    const cyy = Math.cos(thY), syy = Math.sin(thY);
    const cxx = Math.cos(thX), sxx = Math.sin(thX);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    // project each vertex: spin about Y, then a nod about X; near = z > 0
    const P = VERTS.map((v) => {
      const x1 = v[0] * cyy + v[2] * syy;
      const y1 = v[1];
      const z1 = -v[0] * syy + v[2] * cyy;
      const y2 = y1 * cxx - z1 * sxx;
      const z2 = y1 * sxx + z1 * cxx;
      return { x: cx + x1 * Rs * (1 + 0.03 * strike), y: cy + y2 * Rs * (1 + 0.03 * strike), z: z2 };
    });

    const spineLen = 1.25 + (d && d.age < beatLen * 2 ? 0.5 * Math.sin(Math.PI * Math.min(1, d.age / (beatLen * 2))) : 0);

    // three depth buckets, drawn far to near
    const tiers = [[0.12, 0.5], [0.3, 0.9], [0.8, 1.2]];
    for (let tier = 0; tier < 3; tier++) {
      const [alpha, lw] = tiers[tier];
      ctx.strokeStyle = `rgba(255,255,252,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      for (const [a, b] of EDGES) {
        const z = (P[a].z + P[b].z) / 2;
        const t2 = z < -0.15 ? 0 : z > 0.15 ? 2 : 1;
        if (t2 !== tier) continue;
        ctx.moveTo(P[a].x, P[a].y); ctx.lineTo(P[b].x, P[b].y);
      }
      ctx.stroke();
    }

    // the spines at the icosahedron's twelve corners
    const spineAlpha = 0.5 + 0.4 * strike;
    ctx.strokeStyle = `rgba(255,255,250,${spineAlpha})`;
    ctx.lineWidth = 1.1;
    ctx.beginPath();
    for (let k = 0; k < SPINES; k++) {
      const v = VERTS[k];
      const x1 = v[0] * cyy + v[2] * syy;
      const y1 = v[1];
      const z1 = -v[0] * syy + v[2] * cyy;
      const y2 = y1 * cxx - z1 * sxx;
      const z2 = y1 * sxx + z1 * cxx;
      if (z2 <= 0) continue;               // only the near side
      ctx.moveTo(cx + x1 * Rs, cy + y2 * Rs);
      ctx.lineTo(cx + x1 * Rs * spineLen, cy + y2 * Rs * spineLen);
    }
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
