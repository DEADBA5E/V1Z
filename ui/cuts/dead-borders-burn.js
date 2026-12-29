// dead-borders-burn — world-of-less r3/1 ported to a cut: invented borders burn
// off a spinning wireframe globe.
//
// A procedural globe — a few rough land blobs, a sparse graticule, and great-circle
// Voronoi borders clipped to land — spins in an orthographic view, tilted 16°.
// The borders burn from both ends of each line as ember fuses: a bright head, a
// short orange tail, then ash that fades, until only the graticule and coastlines
// remain. Coast and graticule are never fuel.
//
// On the music: the spin rides the mid band, a drop snaps every border back whole
// (the largest change near it), the low band breathes the ember's reach, and the
// high band hastens the fuse. The black background is transparent (the droid's
// see-through rule), so the ember lines float over MilkDrop; their luma is what
// the droid's recolor keeps.
//
// Faithful to the r3/1 sketch (its seed, blobs, waves, graticule, great-circle
// Voronoi borders and ember palette), less the SAYLESS wordmark, which is left
// out so the cut stays deterministic across hosts and text-free over MilkDrop.

const TAU = Math.PI * 2, DEG = Math.PI / 180, TILT = 16 * DEG;

let S = 20261202;
const rnd = () => { S = (S * 1664525 + 1013904223) >>> 0; return S / 4294967296; };
const v3 = (lat, lon) => [Math.cos(lat) * Math.sin(lon), Math.sin(lat), Math.cos(lat) * Math.cos(lon)];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const nrm = (a) => { const l = Math.hypot(a[0], a[1], a[2]); return [a[0] / l, a[1] / l, a[2] / l]; };
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const ang = (a, b) => Math.acos(Math.max(-1, Math.min(1, dot(a, b))));
const runit = () => v3(Math.asin(2 * rnd() - 1), rnd() * TAU);

// --- land: a few rough blobs, no names (the r3/1 field) ---
const blobs = [];
for (let i = 0; i < 6; i++) blobs.push({ c: v3((rnd() * 95 - 45) * DEG, (i * 60 + rnd() * 30) * DEG), r: 0.32 + rnd() * 0.3 });
const waves = [];
for (let i = 0; i < 7; i++) waves.push({ d: runit(), f: 3 + rnd() * 6, a: 0.04 + rnd() * 0.06, p: rnd() * TAU });
function land(p) {
  let s = -9;
  for (const b of blobs) s = Math.max(s, b.r - ang(p, b.c));
  for (const w of waves) s += w.a * Math.sin(w.f * dot(p, w.d) * Math.PI + w.p);
  return s;
}

// --- chain segment soup into polylines (as r3/1 chains its contours) ---
const key = (a, b) => (a < b ? a + "|" + b : b + "|" + a);
function chain(segs) {
  const adj = new Map();
  segs.forEach((s, i) => s.forEach((e) => { if (!adj.has(e.k)) adj.set(e.k, []); adj.get(e.k).push(i); }));
  const used = new Uint8Array(segs.length), lines = [];
  for (let i = 0; i < segs.length; i++) {
    if (used[i]) continue;
    used[i] = 1;
    const line = [segs[i][0].p, segs[i][1].p];
    const ends = [segs[i][0].k, segs[i][1].k];
    for (const dir of [1, 0]) {
      for (;;) {
        const end = ends[dir ? 1 : 0];
        const nx = (adj.get(end) || []).find((n) => !used[n]);
        if (nx === undefined) break;
        used[nx] = 1;
        const s = segs[nx], o = s[0].k === end ? s[1] : s[0];
        if (dir) { line.push(o.p); ends[1] = o.k; } else { line.unshift(o.p); ends[0] = o.k; }
      }
    }
    lines.push(line);
  }
  return lines;
}

// --- the grids ---
const NX = 361, NY = 181;
const toPt = (i, j) => v3((j * 1 - 90) * DEG, (i * 1 - 180) * DEG);

// coastlines, from the land field at 0
const lf = new Float32Array(NX * NY);
for (let j = 0; j < NY; j++) for (let i = 0; i < NX; i++) lf[j * NX + i] = land(toPt(i, j));
function contours(field, thr) {
  const segs = [];
  const at = (i, j) => field[j * NX + i];
  const pt = (i0, j0, i1, j1) => {
    const a = at(i0, j0) - thr, b = at(i1, j1) - thr, u = a / (a - b);
    return toPt(i0 + (i1 - i0) * u, j0 + (j1 - j0) * u);
  };
  for (let j = 0; j < NY - 1; j++) for (let i = 0; i < NX - 1; i++) {
    const c = [[i, j], [i + 1, j], [i + 1, j + 1], [i, j + 1]];
    const ins = c.map(([a, b]) => at(a, b) > thr);
    const cr = [];
    for (let e = 0; e < 4; e++) {
      const A = c[e], B = c[(e + 1) % 4];
      if (ins[e] !== ins[(e + 1) % 4]) cr.push({ k: key(A[1] * NX + A[0], B[1] * NX + B[0]), p: pt(A[0], A[1], B[0], B[1]) });
    }
    if (cr.length === 2) segs.push([cr[0], cr[1]]);
    else if (cr.length === 4) { segs.push([cr[0], cr[1]]); segs.push([cr[2], cr[3]]); }
  }
  return chain(segs);
}
const coast = contours(lf, 0);

// great-circle Voronoi borders, clipped to land: each land cell's nearest seed,
// then the cell edges where the nearest seed changes
const seeds = [];
for (let i = 0; i < 64; i++) seeds.push(runit());
const owner = new Int16Array(NX * NY).fill(-1);
for (let j = 0; j < NY; j++) for (let i = 0; i < NX; i++) {
  const idx = j * NX + i;
  if (lf[idx] <= 0) continue;
  const p = toPt(i, j);
  let best = -1, bd = -2;
  for (let q = 0; q < seeds.length; q++) { const d = dot(p, seeds[q]); if (d > bd) { bd = d; best = q; } }
  owner[idx] = best;
}
// the borders: each cell edge whose two land cells belong to different Voronoi
// cells is one crossing; chain crossings that share a corner and a cell pair,
// so each border is a polyline that stops where three cells meet (a crossing).
const borderEdges = [];
{
  const mid = (i, j) => v3((j * 1 - 90) * DEG, (i * 1 - 180) * DEG);
  const corner = (i, j) => i + "," + j;
  const pair = (a, b) => (a < b ? a + "|" + b : b + "|" + a);
  for (let j = 0; j < NY; j++) for (let i = 0; i < NX; i++) {
    const a = owner[j * NX + i];
    if (a < 0) continue;
    if (i + 1 < NX) {
      const b = owner[j * NX + i + 1];
      if (b >= 0 && b !== a) borderEdges.push({ pt: mid(i + 0.5, j), corners: [corner(i + 1, j), corner(i + 1, j + 1)], pair: pair(a, b) });
    }
    if (j + 1 < NY) {
      const b = owner[(j + 1) * NX + i];
      if (b >= 0 && b !== a) borderEdges.push({ pt: mid(i, j + 0.5), corners: [corner(i, j + 1), corner(i + 1, j + 1)], pair: pair(a, b) });
    }
  }
}
function chainBorders(edges) {
  const cornerMap = new Map();
  edges.forEach((e, i) => { for (const c of e.corners) { if (!cornerMap.has(c)) cornerMap.set(c, []); cornerMap.get(c).push(i); } });
  const used = new Uint8Array(edges.length), lines = [];
  for (let i = 0; i < edges.length; i++) {
    if (used[i]) continue;
    used[i] = 1;
    const line = [edges[i].pt];
    const ends = [edges[i].corners[0], edges[i].corners[1]];
    for (const dir of [1, 0]) {
      for (;;) {
        const ck = ends[dir ? 1 : 0];
        const nx = (cornerMap.get(ck) || []).find((n) => !used[n] && edges[n].pair === edges[i].pair);
        if (nx === undefined) break;
        used[nx] = 1;
        const e = edges[nx];
        const oc = e.corners[0] === ck ? e.corners[1] : e.corners[0];
        if (dir) { line.push(e.pt); ends[1] = oc; } else { line.unshift(e.pt); ends[0] = oc; }
      }
    }
    lines.push(line);
  }
  return lines;
}
const BORDERS = chainBorders(borderEdges)
  .filter((l) => l.length >= 3)
  .map((pts) => {
    const len = [0];
    for (let m = 1; m < pts.length; m++) len.push(len[m - 1] + ang(pts[m - 1], pts[m]));
    const L = len[len.length - 1];
    return L < 0.02 ? null : { pts, f: len.map((s) => s / L), ignA: rnd() * 0.4, ignB: rnd() * 0.4 };
  })
  .filter(Boolean);

// graticule: sparse, 30°
const grat = [];
for (let lo = 0; lo < 360; lo += 30) { const l = []; for (let la = -90; la <= 90; la += 3) l.push(v3(la * DEG, lo * DEG)); grat.push(l); }
for (let la = -60; la <= 60; la += 30) { const l = []; for (let lo = 0; lo <= 360; lo += 3) l.push(v3(la * DEG, lo * DEG)); grat.push(l); }

// --- the ember palette (r3/1) ---
const TAIL = 0.4, ASH = 3.0;
function fuseStyle(age) {
  if (age < TAIL) { const k = age / TAIL; return [`rgb(255,${(225 - 125 * k) | 0},${(150 - 130 * k) | 0})`, 2.2 - 0.8 * k]; }
  const k = (age - TAIL) / ASH;
  return [`rgba(110,92,84,${0.55 * (1 - k)})`, 1];
}

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// how long a full burn takes: from one drop to the next, else a 32-bar phrase
function spanOf(r, t) {
  const d = lastDrop(r, t);
  const next = r.moments.find((m) => m.t > t && m.kind === "drop");
  if (next) return Math.max(2, next.t - (d ? d.t : 0));
  return Math.max(2, (60 / r.bpm) * r.beats_per_bar * 32);
}

export default {
  name: "dead-borders-burn",
  about: "a wireframe globe whose invented borders burn off as ember fuses, leaving only the coast and graticule; a drop snaps them back, the spin rides the mid band",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const reading = input.reading;
    const c = clock(reading, t);
    const d = lastDrop(reading, t);
    const t0 = d ? d.t : 0;
    const span = spanOf(reading, t);
    const u = Math.min(1, (t - t0) / span);
    const { w, h } = shape;
    const R = Math.min(w, h) * 0.42;
    const cx = w / 2, cy = h / 2;
    const rot = t * (0.10 + 0.30 * c.mid) * TAU / 2;
    const cr = Math.cos(rot), sr = Math.sin(rot);
    const ct = Math.cos(TILT), st = Math.sin(TILT);
    const proj = (p) => {
      let x = p[0], y = p[1], z = p[2];
      const x2 = x * cr + z * sr; z = -x * sr + z * cr; x = x2;
      const y2 = y * ct - z * st, z2 = y * st + z * ct;
      return [cx + R * x, cy - R * y2, z2];
    };
    const trace = (pts, move, line) => {
      let pen = false;
      for (let k = 0; k < pts.length; k++) {
        const q = proj(pts[k]);
        if (q[2] > 0) { if (!pen) { pen = true; move(q); } line(q); }
        else pen = false;
      }
    };

    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.clearRect(0, 0, w, h);

    // limb + graticule + coast: these stay
    ctx.strokeStyle = "rgba(255,110,40,0.22)";
    ctx.lineWidth = 1;
    ctx.beginPath(); ctx.arc(cx, cy, R, 0, TAU); ctx.stroke();
    ctx.strokeStyle = "rgba(255,110,50,0.13)";
    ctx.beginPath();
    for (const l of grat) trace(l, (q) => ctx.moveTo(q[0], q[1]), (q) => ctx.lineTo(q[0], q[1]));
    ctx.stroke();
    ctx.strokeStyle = "rgba(255,150,95,0.6)";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    for (const l of coast) trace(l, (q) => ctx.moveTo(q[0], q[1]), (q) => ctx.lineTo(q[0], q[1]));
    ctx.stroke();

    // intact borders in dull ember, then the fuses over them
    ctx.strokeStyle = "rgba(200,62,28,0.75)";
    ctx.lineWidth = 1.1;
    for (const b of BORDERS) {
      const burnP = (f) => Math.min(b.ignA + f, b.ignB + (1 - f));
      ctx.beginPath();
      let pen = false;
      for (let k = 0; k < b.pts.length; k++) {
        if (u >= burnP(b.f[k])) { pen = false; continue; }
        const q = proj(b.pts[k]);
        if (q[2] > 0) { pen ? ctx.lineTo(q[0], q[1]) : (ctx.moveTo(q[0], q[1]), pen = true); }
        else pen = false;
      }
      ctx.stroke();
    }

    // the fuses: each segment's age since the nearest head passed it
    const reach = 1.0 + 0.5 * c.low;
    const haste = 1.0 + 0.6 * c.high;
    for (const b of BORDERS) {
      const burnP = (f) => Math.min(b.ignA + f, b.ignB + (1 - f));
      for (let k = 1; k < b.pts.length; k++) {
        const burn = Math.max(burnP(b.f[k - 1]), burnP(b.f[k]));
        const age = (u - burn) * span * (1 / haste);
        if (age < 0 || age > (TAIL + ASH) * reach) continue;
        const [s2, lw] = fuseStyle(age);
        const q0 = proj(b.pts[k - 1]), q1 = proj(b.pts[k]);
        if (q0[2] <= 0 || q1[2] <= 0) continue;
        ctx.strokeStyle = s2;
        ctx.lineWidth = lw;
        ctx.beginPath(); ctx.moveTo(q0[0], q0[1]); ctx.lineTo(q1[0], q1[1]); ctx.stroke();
      }
    }
  },
};
