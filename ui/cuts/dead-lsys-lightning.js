// dead-lsys-lightning — a Lichtenberg figure: lightning captured in a sheet.
//
// When a discharge is driven into an insulator (an acrylic block, a charged
// film) it leaves a permanent dendritic fossil — a Lichtenberg figure. The
// physics is the dielectric breakdown model (Niemeyer, Pietronero & Wiesmann,
// 1984): the discharge channel is a conductor held at potential 0, the sheet
// beyond is at 1, and the electric field between solves Laplace's equation.
// The channel grows where the field is strongest — each cell on its boundary
// joins with probability proportional to E^eta (eta = 2, which branches
// lavishly). Here the field is relaxed by SOR on a small grid, warm-started
// from the last step, and the figure grows outward from the strike point into
// a ring boundary, as the real fossil radiates from the electrode.
//
// The drop drives the strike: the figure grows out over a second and a half,
// blazes, and then cools over the phrase. Each kick after the strike sends a
// restrike down the channels, as real flashes reuse their paths. In the long
// quiet between drops, corona wisps probe from the strike point, breathing
// with the highs. Light on nothing: only the discharge is drawn.

const GW = 96, GH = 54, GN = GW * GH;   // the field's grid
const ETA = 2.0;                        // the breakdown exponent
const SWEEPS = 2;                       // relaxation sweeps per growth step
const OMEGA = 1.8;                      // SOR over-relaxation
const CELLS = 980;                      // cells in a full figure
const TAU = Math.PI * 2;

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

// the last drop at or before t; the track's start is the first strike
function lastDrop(r, t) {
  let out = { t: 0, n: 0 };
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = { t: m.t, n }; } }
  return { ...out, age: t - out.t };
}

function prng(seed) {
  let s = (seed >>> 0) || 1;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}

// --- the breakdown simulation, built once per strike and cached ---

let sim = { drop: -1, order: null, parent: null, depth: null, hasChild: null, cx: 0, cy: 0, corona: null };

function strike(drop) {
  if (sim.drop === drop.n) return sim;
  const rnd = prng((0x9e11 ^ (drop.n * 2654435761)) >>> 0);
  const phi = new Float32Array(GN).fill(1);
  const grounded = new Uint8Array(GN);
  const active = new Uint8Array(GN);
  const R = (GH - 1) / 2, cx0 = (GW - 1) / 2, cy0 = (GH - 1) / 2;
  const inRing = (x, y) => { const dx = (x - cx0) * (GH / GW), dy = y - cy0; return Math.hypot(dx, dy) < R; };
  const sx = GW >> 1, sy = GH >> 1;
  grounded[sy * GW + sx] = 1; phi[sy * GW + sx] = 0;
  const mark = (x, y) => {
    for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++) {
      const nx = x + dx, ny = y + dy;
      if (nx >= 0 && nx < GW && ny >= 0 && ny < GH && inRing(nx, ny)) active[ny * GW + nx] = 1;
    }
  };
  mark(sx, sy);  const relax = (n) => {
    for (let s = 0; s < n; s++) {
      for (let y = 0; y < GH; y++) {
        const at = y * GW;
        for (let x = 0; x < GW; x++) {
          const i = at + x;
          if (grounded[i] || !active[i]) continue;
          const l = x > 0 && inRing(x - 1, y) ? phi[i - 1] : 1, rr = x < GW - 1 && inRing(x + 1, y) ? phi[i + 1] : 1;
          const u = y > 0 && inRing(x, y - 1) ? phi[i - GW] : 1, dn = y < GH - 1 && inRing(x, y + 1) ? phi[i + GW] : 1;
          phi[i] += (0.25 * (l + rr + u + dn) - phi[i]) * OMEGA;
        }
      }
    }
  };
  relax(140);
  const inC = new Uint8Array(GN);
  let cands = [];
  const push = (ni) => { if (ni >= 0 && ni < GN && !inC[ni] && !grounded[ni]) { inC[ni] = 1; cands.push(ni); } };
  // growth reaches diagonally too, so branches are not chained to the grid's
  // axes; the field itself is solved on the four neighbours, as Laplace wants
  const NB = [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1]];
  for (const [dx, dy] of NB) push((sy + dy) * GW + sx + dx);

  const order = [];
  const parent = new Int32Array(GN).fill(-1);
  const depth = new Uint16Array(GN);
  const hasChild = new Uint8Array(GN);
  let steps = 0;
  while (steps < CELLS) {
    relax(SWEEPS);
    if (steps % 16 === 0) cands = cands.filter((ci) => !grounded[ci]);
    if (!cands.length) break;
    let total = 0;
    for (const ci of cands) { if (!grounded[ci]) total += Math.pow(phi[ci], ETA); }
    if (total <= 0) break;
    let pick = rnd() * total, chosen = -1;
    for (const ci of cands) { if (grounded[ci]) continue; pick -= Math.pow(phi[ci], ETA); if (pick <= 0) { chosen = ci; break; } }
    if (chosen < 0) chosen = cands[cands.length - 1];
    // the parent is the grounded neighbour that pulls hardest (lowest phi)
    let par = -1, best = 2;
    const cx = chosen % GW, cy = (chosen / GW) | 0;
    for (const [dx, dy] of NB) {
      const nx = cx + dx, ny = cy + dy;
      if (nx < 0 || nx >= GW || ny < 0 || ny >= GH) continue;
      const ni = ny * GW + nx;
      if (grounded[ni] && phi[ni] < best) { best = phi[ni]; par = ni; }
    }
    grounded[chosen] = 1; phi[chosen] = 0; steps++;
    parent[chosen] = par; depth[chosen] = par >= 0 ? depth[par] + 1 : 0;
    if (par >= 0) hasChild[par] = 1;
    order.push(chosen);
    mark(cx, cy);
    for (const [dx, dy] of NB) {
      const nx = cx + dx, ny = cy + dy;
      if (nx >= 0 && nx < GW && ny >= 0 && ny < GH && inRing(nx, ny)) push(ny * GW + nx);
    }
  }

  // corona wisps, a fresh few per bar for the quiet between strikes
  const corona = [];
  for (let b = 0; b < 40; b++) {
    const rr = prng((0x77 ^ (drop.n * 131) ^ (b * 7877)) >>> 0);
    const wisps = [];
    for (let k = 0; k < 3; k++) {
      let dir = rr() * TAU;
      let x2 = sx, y2 = sy;
      const pts = [[x2, y2]];
      const len = 4 + Math.floor(rr() * 8);
      for (let i = 0; i < len; i++) {
        dir += (rr() - 0.5) * 1.0;
        x2 += Math.cos(dir) * 1.5; y2 += Math.sin(dir) * 1.5;
        if (!inRing(Math.round(x2), Math.round(y2))) break;
        pts.push([x2, y2]);
      }
      wisps.push(pts);
    }
    corona.push(wisps);
  }

  sim = { drop: drop.n, order, parent, depth, hasChild, cx: sx, cy: sy, corona };
  return sim;
}

export default {
  name: "dead-lsys-lightning",
  about: "a Lichtenberg figure grown by its own Laplace field (dielectric breakdown, eta=2); the drop drives the strike, the kicks send restrikes down the old channels, corona probes in the quiet",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const s = strike(d);

    ctx.clearRect(0, 0, w, h);

    // lay the grid over the frame, preserving its aspect
    const cell = Math.min(w / GW, h / GH);
    const ox = (w - GW * cell) / 2, oy = (h - GH * cell) / 2;
    const px = (i) => ox + (i % GW + 0.5) * cell;
    const py = (i) => oy + ((i / GW | 0) + 0.5) * cell;

    // the figure grows outward over the first 1.5 s of a strike
    const total = s.order.length;
    const grown = Math.min(total, Math.floor(total * Math.min(1, d.age / 1.5)));
    const ink = 0.55 + 0.45 * c.full;

    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    // restrikes: each kick after the strike relights the channels, decaying fast
    let restrike = 0;
    for (let b = Math.max(0, c.beat - 3); b <= c.beat; b++) {
      const dt = t - r.beats[b];
      if (dt < 0 || dt > 1.2) continue;
      restrike = Math.max(restrike, c.low * Math.exp(-dt / 0.28));
    }
    // the channel's light: a blaze while it grows, then a long cooling, then the kicks
    let glow = 0.15 * Math.exp(-Math.max(0, d.age - 1.5) / 8);
    if (d.age < 2.0) glow = Math.max(glow, 0.9 * (1 - Math.max(0, d.age - 1.5) / 0.5));
    glow = Math.max(glow, restrike * 0.8);

    if (grown > 0) {
      const a = Math.min(1, (0.3 + 0.7 * glow) * ink);
      // The channel is drawn through the midpoints of its cell edges: a grid
      // step's hard corner becomes a diagonal cut, and the staircase reads as
      // a jagged discharge rather than a maze.
      const cxp = (i) => px(i), cyp = (i) => py(i);
      // Walk each branch from its tip back to the root, then stroke the chain
      // as a rounded polyline: every grid corner becomes a quadratic through
      // the cell centre, so the staircase reads as a jagged discharge.
      const chain = [];
      const draw = () => {
        ctx.beginPath();
        for (let i = 0; i < grown; i++) {
          const tip = s.order[i];
          if (s.hasChild[tip]) continue;             // only tips start a chain
          chain.length = 0;
          let cur = tip;
          while (cur >= 0) { chain.push(cxp(cur), cyp(cur)); cur = s.parent[cur]; }
          const n = chain.length / 2;
          if (n < 2) continue;
          ctx.moveTo(chain[0], chain[1]);
          if (n === 2) { ctx.lineTo(chain[2], chain[3]); continue; }
          ctx.lineTo((chain[0] + chain[2]) / 2, (chain[1] + chain[3]) / 2);
          for (let k = 1; k < n - 1; k++) {
            const x0 = chain[2 * k], y0 = chain[2 * k + 1];
            const x1 = chain[2 * k + 2], y1 = chain[2 * k + 3];
            ctx.quadraticCurveTo(x0, y0, (x0 + x1) / 2, (y0 + y1) / 2);
          }
          ctx.lineTo(chain[2 * n - 2], chain[2 * n - 1]);
        }
      };
      // a wide dim halo under the bright channel
      ctx.strokeStyle = `rgba(255,248,238,${0.13 * a})`;
      ctx.lineWidth = cell * 1.5;
      ctx.lineJoin = "round";
      draw(); ctx.stroke();
      ctx.strokeStyle = `rgba(255,255,252,${a})`;
      ctx.lineWidth = Math.max(0.6, cell * 0.3 * (1 + 0.6 * glow));
      draw(); ctx.stroke();
      // the strike point burns hottest
      const flash = d.age < 1.6 ? 1 - Math.max(0, d.age - 1.5) / 0.16 : restrike * 0.5;
      if (flash > 0.02) {
        const gx = px(s.cy * GW + s.cx), gy = py(s.cy * GW + s.cx);
        const g2 = ctx.createRadialGradient(gx, gy, 0, gx, gy, cell * 9);
        g2.addColorStop(0, `rgba(255,255,252,${0.6 * flash})`);
        g2.addColorStop(1, "rgba(255,248,238,0)");
        ctx.fillStyle = g2;
        ctx.beginPath(); ctx.arc(gx, gy, cell * 9, 0, TAU); ctx.fill();
      }
    }

    // corona: faint probes from the strike point in the quiet, with the highs
    if (d.age > 3) {
      const bar = s.corona[((c.bar % 40) + 40) % 40];
      const breath = 0.05 + 0.26 * c.high * (0.5 + 0.5 * Math.sin(t * 2.6));
      ctx.strokeStyle = `rgba(255,252,246,${Math.min(0.5, breath)})`;
      ctx.lineWidth = Math.max(0.5, cell * 0.22);
      ctx.beginPath();
      for (const pts of bar) {
        for (let i = 1; i < pts.length; i++) {
          ctx.moveTo(ox + pts[i - 1][0] * cell, oy + pts[i - 1][1] * cell);
          ctx.lineTo(ox + pts[i][0] * cell, oy + pts[i][1] * cell);
        }
      }
      ctx.stroke();
      ctx.fillStyle = `rgba(255,255,252,${0.28 + 0.4 * c.high})`;
      ctx.beginPath(); ctx.arc(px(s.cy * GW + s.cx), py(s.cy * GW + s.cx), Math.max(1, cell * 0.6), 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
