// dead-frame-kolam — a sona threshold drawing at the four corners of the
// frame, drawn in one unbroken line.
//
// The kolam (Tamil pulli kolam, the Chokwe's sona): a lattice of dots, and a
// single line that weaves around every dot and comes home without lifting.
// The construction is the mirror-curve one: around each dot the line turns a
// quarter circle, pairing its arms by the dot's checkerboard parity, and at
// the threshold it reflects — a scallop back along the rim. On an odd grid
// the whole knot is one closed circuit (an Eulerian tour of the medial
// graph), which is why the kolam is drawn without lifting the hand.
//
// On the music: a bright pulse runs the line as if it were being powdered
// fresh (one full circuit every two bars), the dots breathe on the beat, and
// a drop tightens the lattice from five dots to seven for two bars.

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

function lastDrop(r, t) {
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

// Build the kolam on n×n dots (grid units, dots at integer points).
// Returns { loops: [ [x0,y0, x1,y1, ...], ... ] } — closed polylines.
function kolam(n) {
  const arcs = [];   // {cx, cy, a0, a1, k0, k1} — quarter/half arcs, radius .5
  const KEY = (x, y) => `${Math.round(x * 2)},${Math.round(y * 2)}`;
  const add = (cx, cy, a0, a1) => {
    const p0 = [cx + 0.5 * Math.cos(a0), cy + 0.5 * Math.sin(a0)];
    const p1 = [cx + 0.5 * Math.cos(a1), cy + 0.5 * Math.sin(a1)];
    arcs.push({ cx, cy, a0, a1, k0: KEY(p0[0], p0[1]), k1: KEY(p1[0], p1[1]) });
  };
  const dAng = (a0, a1) => Math.atan2(Math.sin(a1 - a0), Math.cos(a1 - a0));
  // the turns around each dot: arms E=0, S=π/2 (y is down), W=π, N=−π/2
  const arm = { E: 0, S: Math.PI / 2, W: Math.PI, N: -Math.PI / 2 };
  for (let i = 0; i < n; i++) for (let j = 0; j < n; j++) {
    const pairs = ((i + j) & 1) === 0 ? [["N", "E"], ["S", "W"]] : [["N", "W"], ["S", "E"]];
    for (const [a, b] of pairs) {
      const a0 = arm[a], a1 = arm[b];
      add(i, j, a0, a0 + dAng(a0, a1));
    }
  }
  // the threshold: stubs in perimeter order, paired consecutively
  const walk = [];
  for (let i = 0; i < n; i++) walk.push([i, -0.5, "T"]);
  for (let j = 0; j < n; j++) walk.push([n - 0.5, j, "R"]);
  for (let i = n - 1; i >= 0; i--) walk.push([i, n - 0.5, "B"]);
  for (let j = n - 1; j >= 0; j--) walk.push([-0.5, j, "L"]);
  for (let k = 0; k < walk.length; k += 2) {
    const A = walk[k], B = walk[(k + 1) % walk.length];
    if (A[2] === B[2]) {
      // a scallop along one side: a semicircle bulging outward
      const mx = (A[0] + B[0]) / 2, my = (A[1] + B[1]) / 2;
      const aA = Math.atan2(A[1] - my, A[0] - mx);
      const out = { T: -Math.PI / 2, R: 0, B: Math.PI / 2, L: Math.PI }[A[2]];
      // sweep a half turn from A, through the outward direction, to B
      add(mx, my, aA, aA + (dAng(aA, out) >= 0 ? Math.PI : -Math.PI));
      arcs[arcs.length - 1].k1 = KEY(B[0], B[1]);
    } else {
      // a corner wrap: a quarter circle around the corner dot, through the
      // outward quadrant (the two stubs sit on its outward arms)
      const ci = Math.max(A[0], B[0]) > n - 1.6 ? n - 1 : 0;
      const cj = Math.max(A[1], B[1]) > n - 1.6 ? n - 1 : 0;
      const aA = Math.atan2(A[1] - cj, A[0] - ci);
      const aB = Math.atan2(B[1] - cj, B[0] - ci);
      add(ci, cj, aA, aA + dAng(aA, aB));
    }
  }
  // chain the arcs into closed loops
  const at = new Map();
  arcs.forEach((a, i) => {
    for (const k of [a.k0, a.k1]) {
      if (!at.has(k)) at.set(k, []);
      at.get(k).push(i);
    }
  });
  const used = new Uint8Array(arcs.length);
  const loops = [];
  for (let s = 0; s < arcs.length; s++) {
    if (used[s]) continue;
    used[s] = 1;
    const loop = [];
    let arc = arcs[s], flip = false;
    for (;;) {
      // sample this arc from its current end to the other
      const a0 = flip ? arc.a1 : arc.a0, a1 = flip ? arc.a0 : arc.a1;
      const steps = 5;
      for (let k2 = 0; k2 <= steps; k2++) {
        const aa = a0 + (a1 - a0) * (k2 / steps);
        loop.push(arc.cx + 0.5 * Math.cos(aa), arc.cy + 0.5 * Math.sin(aa));
      }
      const endKey = flip ? arc.k0 : arc.k1;
      const next = (at.get(endKey) || []).find((i) => !used[i]);
      if (next === undefined) break;
      used[next] = 1;
      const na = arcs[next];
      // enter the next arc at the shared end
      flip = na.k0 !== endKey;
      arc = na;
    }
    loops.push(loop);
  }
  return { loops };
}

const cache = {};

export default {
  name: "dead-frame-kolam",
  about: "sona threshold drawings at the frame's corners: one unbroken mirror-curve line around a dot lattice, a pulse running it like fresh powder; a drop tightens the lattice",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const mn = Math.min(w, h);
    const barLen = (60 / r.bpm) * (r.beats_per_bar || 4);

    ctx.clearRect(0, 0, w, h);

    // the lattice: five dots, seven for two bars after a drop
    let n = 5, swell = 0;
    if (d && d.age < 2 * barLen) { n = 7; swell = Math.exp(-d.age / barLen); }
    if (!cache[n]) cache[n] = kolam(n);
    const { loops } = cache[n];

    const s = (mn * 0.165) / (n + 1);
    const mrg = mn * 0.045;
    const strike = Math.pow(1 - c.phase, 2);
    const baseA = 0.16 + 0.10 * c.low;

    // one kolam in each corner, mirrored
    for (const [sx, sy] of [[1, 1], [-1, 1], [1, -1], [-1, -1]]) {
      const ox = sx > 0 ? mrg + s : w - mrg - s;
      const oy = sy > 0 ? mrg + s : h - mrg - s;
      const X = (gx) => ox + sx * gx * s;
      const Y = (gy) => oy + sy * gy * s;

      // the pulli (the dots), breathing on the beat
      ctx.fillStyle = `rgba(255,248,240,${0.28 + 0.35 * strike})`;
      for (let i = 0; i < n; i++) for (let j = 0; j < n; j++) {
        ctx.fillRect(X(i) - 1, Y(j) - 1, 2, 2);
      }

      // the line: dim ground, and the bright powder pulse running it
      ctx.lineCap = "round";
      ctx.lineJoin = "round";
      for (const loop of loops) {
        let L = 0;
        const cum = [0];
        for (let k = 2; k < loop.length; k += 2) {
          L += Math.hypot(loop[k] - loop[k - 2], loop[k + 1] - loop[k - 1]);
          cum.push(L);
        }
        // ground
        ctx.strokeStyle = `rgba(255,246,238,${baseA})`;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(X(loop[0]), Y(loop[1]));
        for (let k = 1; k < loop.length / 2; k++) ctx.lineTo(X(loop[2 * k]), Y(loop[2 * k + 1]));
        ctx.closePath();
        ctx.stroke();
        // the pulse: one circuit per two bars, a bright comet with a tail
        const pos = ((t / (2 * barLen)) % 1) * L;
        const tail = L * 0.22;
        ctx.strokeStyle = `rgba(255,255,250,${0.55 + 0.35 * strike + 0.2 * swell})`;
        ctx.lineWidth = 1.7;
        ctx.beginPath();
        let started = false;
        for (let k = 1; k < loop.length / 2; k++) {
          let back = pos - cum[k];
          if (back < 0) back += L;
          if (back < tail) {
            const x = X(loop[2 * k]), y = Y(loop[2 * k + 1]);
            if (!started) { ctx.moveTo(x, y); started = true; }
            else ctx.lineTo(x, y);
          } else started = false;
        }
        ctx.stroke();
      }
    }
  },
};
