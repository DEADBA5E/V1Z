// dead-glyph-nets — the five Platonic solids, unfolded flat and folded home.
//
// The tetrahedron, cube, octahedron, dodecahedron and icosahedron, each drawn
// as its net — the solid cut open and laid flat on the sheet, as a geometer
// would score it before folding. One solid holds the frame between drops; a
// drop cuts the next one's net and lets it settle. The faces pulse with the
// full band, the edges flash on the beat as the scoring knife passes, and the
// figure turns slowly with the mids. Light on nothing: the sheet shows
// through every face.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  let lo = 0, hi = beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (beats[m] <= t) lo = m + 1; else hi = m; }
  const b = lo - 1;
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

// a regular n-gon of unit edge centred at the origin, its edge-0 apothem on
// the +x axis (edge 0 is the rightmost edge, centred at angle 0)
function ngon(n) {
  const R = 1 / (2 * Math.sin(Math.PI / n));   // circumradius for edge 1
  // a vertex at angle a; edge k runs between vertex k and vertex k+1; edge 0's
  // midpoint is at angle (v0 + v1)/2 = v0 + PI/n: set that to 0
  const v0 = -Math.PI / n;
  const pts = [];
  for (let k = 0; k < n; k++) {
    const a = v0 + k * TAU / n;
    pts.push([R * Math.cos(a), R * Math.sin(a)]);
  }
  return pts;
}
// Grow a net: start from a root face at the origin, then attach each new face
// across edge k of an already-placed face, mirrored to the far side. `spec` is
// a list of [parentIndex, edgeIndex] in the order faces are added (root is 0).
//
// The fresh face's own edge 0 is set onto the shared edge: its centre is the
// parent's centre mirrored across the edge, and it is rotated so its edge-0
// apothem points from its centre back to the shared edge's midpoint.
function growNet(n, spec) {
  const base = ngon(n);
  const centres = [[0, 0]];
  const faces = [base];
  for (const [parent, edge] of spec) {
    const pf = faces[parent];
    const a = pf[edge % n], b = pf[(edge + 1) % n];
    const [pcx, pcy] = centres[parent];
    const fx = (a[0] + b[0]) / 2, fy = (a[1] + b[1]) / 2;   // the edge's midpoint
    const ncx = 2 * fx - pcx, ncy = 2 * fy - pcy;           // centre mirrored across it
    // local edge-0 apothem points at angle 0; rotate it to point at the shared edge
    const rot = Math.atan2(fy - ncy, fx - ncx);
    const ca = Math.cos(rot), sa = Math.sin(rot);
    faces.push(base.map(([x, y]) => [ncx + x * ca - y * sa, ncy + x * sa + y * ca]));
    centres.push([ncx, ncy]);
  }
  let ex = 0;
  for (const f of faces) for (const [x, y] of f) ex = Math.max(ex, Math.hypot(x, y));
  return { faces, extent: ex };
}

// The five nets, grown edge by edge (verified: n faces, no two overlapping).
// In the grown layout an attached face's edge 0 is always its shared edge.
//
// tetrahedron: a central triangle, one folded off each edge
const NET_TETRA = growNet(3, [[0, 0], [0, 1], [0, 2]]);

// cube: a row of three, with the fourth and fifth hung off the middle one
const NET_CUBE = growNet(4, [[0, 0], [1, 2], [2, 2], [1, 1], [1, 3]]);

// octahedron: a central triangle, three round it, then one more off each
const NET_OCTA = growNet(3, [[0, 0], [0, 1], [0, 2], [1, 1], [2, 1], [3, 1], [4, 1]]);

// dodecahedron: a ring of five round a sixth, five more off the ring's outer
// edges, and the cap off one of those
const NET_DODECA = growNet(5, [
  [0, 0], [0, 1], [0, 2], [0, 3], [0, 4],
  [1, 2], [2, 2], [3, 2], [4, 2], [5, 2], [6, 3],
]);

// icosahedron: a band of ten alternating triangles, with a crown of five off
// each side
const NET_ICOSA = growNet(3, [
  [0, 1], [1, 2], [2, 1], [3, 2], [4, 1], [5, 2], [6, 1], [7, 2], [8, 1],
  [0, 2], [2, 2], [4, 2], [6, 2], [8, 2],
  [1, 1], [3, 1], [5, 1], [7, 1], [9, 1],
]);

const NETS = [NET_TETRA, NET_CUBE, NET_OCTA, NET_DODECA, NET_ICOSA];

function dropIndex(r, t) {
  let n = 0, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = m; } }
  return { n, last: out && { ...out, age: t - out.t } };
}

export default {
  name: "dead-glyph-nets",
  about: "the five Platonic solids as their nets, scored flat on the sheet; a drop cuts the next solid's net, the faces breathe with the band, the beat is the knife",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const { n, last } = dropIndex(r, t);
    const net = NETS[n % NETS.length];
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const rot = 0.05 * t + 0.2 * c.mid * Math.sin(t * 0.19);
    const breathe = 1 + 0.04 * Math.sin(t * 0.8) * (0.4 + 0.6 * c.low);
    const scale = Math.min(w, h) * 0.30 / net.extent * breathe;
    const strike = Math.pow(1 - c.phase, 3);
    const ink = Math.min(1, 0.42 + 0.5 * c.full);

    // a drop: the new net is cut, edges drawing themselves over two beats
    let cut = 1;
    if (last && last.age < 2 * beat) cut = Math.min(1, last.age / (2 * beat) * 1.4);

    const ca = Math.cos(rot), sa = Math.sin(rot);
    const put = ([x, y]) => [w / 2 + (x * ca - y * sa) * scale, h / 2 + (x * sa + y * ca) * scale];

    // faces: a faint fill that breathes with the full band
    ctx.beginPath();
    for (const f of net.faces) {
      const p0 = put(f[0]);
      ctx.moveTo(p0[0], p0[1]);
      for (let k = 1; k < f.length; k++) { const p = put(f[k]); ctx.lineTo(p[0], p[1]); }
      ctx.closePath();
    }
    ctx.fillStyle = `rgba(255,246,236,${0.05 + 0.05 * c.full})`;
    ctx.fill();

    // edges: the scoring, cut fresh on a drop, flashing on the beat
    const total = net.faces.reduce((s, f) => s + f.length, 0);
    let edge = 0;
    for (const f of net.faces) {
      for (let k = 0; k < f.length; k++, edge++) {
        if (edge / total > cut) continue;
        const a = put(f[k]), b = put(f[(k + 1) % f.length]);
        const fresh = cut < 1 ? Math.max(0, 1 - (cut - edge / total) * total / 3) : 0;
        ctx.beginPath();
        ctx.moveTo(a[0], a[1]);
        ctx.lineTo(b[0], b[1]);
        ctx.strokeStyle = `rgba(255,250,242,${Math.min(1, (0.38 + 0.3 * strike + 0.5 * fresh) * ink)})`;
        ctx.lineWidth = Math.max(0.7, scale * 0.018 * (1 + 0.6 * strike + fresh));
        ctx.stroke();
      }
    }

    // the vertices, as small punched marks
    for (const f of net.faces) {
      for (const v of f) {
        const p = put(v);
        const rr = Math.max(1, scale * 0.03 * (1 + 0.4 * strike));
        const g = ctx.createRadialGradient(p[0], p[1], 0, p[0], p[1], rr * 2.4);
        g.addColorStop(0, `rgba(255,252,248,${0.4 * ink + 0.3 * strike})`);
        g.addColorStop(1, "rgba(255,244,228,0)");
        ctx.fillStyle = g;
        ctx.beginPath(); ctx.arc(p[0], p[1], rr * 2.4, 0, TAU); ctx.fill();
      }
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
