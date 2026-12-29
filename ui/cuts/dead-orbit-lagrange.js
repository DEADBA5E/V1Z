// dead-orbit-lagrange — the five Lagrange points on the Roche potential.
//
// The circular restricted three-body problem, drawn in the frame that turns
// with the two bodies: the sun fixed left, its planet fixed right, and the
// effective potential Ω (gravity plus the centrifugal term) drawn as a contour
// map. On it sit the five equilibrium points — L1, L2, L3 on the axis, L4 and
// L5 at the equilateral triangles — found honestly by solving ∇Ω = 0. A test
// particle drifts through the field, its drift following the low band, feeling
// the full equations of motion. Every beat the contours breathe. A drop sends
// the particle on a fresh path. Light on nothing: the void between the
// contours stays transparent.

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null, n = -1;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

// Earth–Sun-like mass ratio
const MU = 0.0001;
const X1 = -MU, X2 = 1 - MU; // the two bodies on the axis

// effective potential Ω(x,y) = (x²+y²)/2 + (1-μ)/r1 + μ/r2
function omega(x, y) {
  const r1 = Math.hypot(x - X1, y), r2 = Math.hypot(x - X2, y);
  return 0.5 * (x * x + y * y) + (1 - MU) / Math.max(r1, 1e-4) + MU / Math.max(r2, 1e-4);
}

// the five Lagrange points by Newton's method on ∇Ω = 0 (computed once)
function lagrangePoints() {
  function newton(x, y) {
    for (let k = 0; k < 200; k++) {
      const R1 = Math.hypot(x - X1, y), R2 = Math.hypot(x - X2, y);
      const fx = x - (1 - MU) * (x - X1) / (R1 ** 3) - MU * (x - X2) / (R2 ** 3);
      const fy = y - (1 - MU) * y / (R1 ** 3) - MU * y / (R2 ** 3);
      const h = 1e-6;
      const gx = (xx, yy) => { const A = Math.hypot(xx - X1, yy), B = Math.hypot(xx - X2, yy); return xx - (1 - MU) * (xx - X1) / (A ** 3) - MU * (xx - X2) / (B ** 3); };
      const gy = (xx, yy) => { const A = Math.hypot(xx - X1, yy), B = Math.hypot(xx - X2, yy); return yy - (1 - MU) * yy / (A ** 3) - MU * yy / (B ** 3); };
      const dfxdx = (gx(x + h, y) - gx(x - h, y)) / (2 * h), dfxdy = (gx(x, y + h) - gx(x, y - h)) / (2 * h);
      const dfydx = (gy(x + h, y) - gy(x - h, y)) / (2 * h), dfydy = (gy(x, y + h) - gy(x, y - h)) / (2 * h);
      const det = dfxdx * dfydy - dfxdy * dfydx;
      const dx = (-fx * dfydy + fy * dfxdy) / det, dy = (-dfxdx * fy + dfydx * fx) / det;
      x += dx; y += dy;
      if (Math.hypot(dx, dy) < 1e-12) break;
    }
    return [x, y];
  }
  return [newton(0.99, 0), newton(1.01, 0), newton(-1, 0), newton(0.5, 0.866), newton(0.5, -0.866)];
}
const LPTS = lagrangePoints();

// a test particle in the rotating frame: ẍ − 2ẏ = ∂Ω/∂x, ÿ + 2ẋ = ∂Ω/∂y
function makeParticle(seed) {
  const h = (n) => { const x = Math.sin(seed * 91 + n * 47) * 43758.5453; return x - Math.floor(x); };
  // start near L4 with a small offset, the classic stable region
  return {
    x: LPTS[3][0] + (h(1) - 0.5) * 0.1,
    y: LPTS[3][1] + (h(2) - 0.5) * 0.1,
    vx: (h(3) - 0.5) * 0.05,
    vy: (h(4) - 0.5) * 0.05,
    trail: [],
  };
}
function stepParticle(p, dt) {
  const R1 = Math.hypot(p.x - X1, p.y), R2 = Math.hypot(p.x - X2, p.y);
  const Ox = p.x - (1 - MU) * (p.x - X1) / (R1 ** 3) - MU * (p.x - X2) / (R2 ** 3);
  const Oy = p.y - (1 - MU) * p.y / (R1 ** 3) - MU * p.y / (R2 ** 3);
  // Coriolis + potential gradient
  const ax = 2 * p.vy + Ox, ay = -2 * p.vx + Oy;
  p.vx += ax * dt; p.vy += ay * dt;
  p.x += p.vx * dt; p.y += p.vy * dt;
}

let particle = makeParticle(0), seededFor = -1, lastT = -1;

export default {
  name: "dead-orbit-lagrange",
  about: "the five Lagrange points on the Roche effective potential, solved from ∇Ω=0, with a test particle drifting the field; the lows carry its drift, a drop sends it anew",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    if (d && d.n !== seededFor) { seededFor = d.n; particle = makeParticle(d.n + 1); }
    if (lastT < 0 || t < lastT) { /* rewind */ }

    const cx = w / 2, cy = h / 2;
    // the rotating frame spans about 1.6 separation units across the small sky
    const sc = Math.min(w, h) * 0.42 / 1.5 * (0.92 + 0.18 * c.low);
    const beat = Math.pow(1 - c.phase, 2);
    const X = (x) => cx + x * sc, Y = (y) => cy - y * sc;

    // advance the particle a few steps a frame, its pace following the lows
    if (lastT >= 0 && t > lastT) {
      const pace = 0.4 + 2.2 * c.low;
      const steps = Math.min(40, Math.max(2, Math.round((t - lastT) * 60 * pace)));
      for (let k = 0; k < steps; k++) {
        stepParticle(particle, 0.004);
        particle.trail.push([particle.x, particle.y]);
      }
      if (particle.trail.length > 500) particle.trail.splice(0, particle.trail.length - 500);
    }
    lastT = t;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineJoin = ctx.lineCap = "round";

    // --- the contour map of Ω: marching-squares iso-lines, breathing on the beat ---
    // For each level we walk a coarse grid and draw the crossing segments, so the
    // characteristic Roche lobes and the L4/L5 basins emerge.
    const N = 42;
    const levels = [1.60, 1.75, 2.0, 2.4, 3.0];
    const ca = 0.10 + 0.08 * c.mid + 0.06 * beat;
    ctx.strokeStyle = `rgba(255,246,232,${ca})`;
    ctx.lineWidth = 0.9;
    ctx.beginPath();
    const grid = new Float32Array((N + 1) * (N + 1));
    for (let gy = 0; gy <= N; gy++) for (let gx = 0; gx <= N; gx++)
      grid[gy * (N + 1) + gx] = omega(-1.6 + (3.2 * gx) / N, -1.6 + (3.2 * gy) / N);
    const cell = 3.2 / N;
    for (let li = 0; li < levels.length; li++) {
      const L = levels[li] * (1 + 0.015 * beat);
      for (let gy = 0; gy < N; gy++) {
        for (let gx = 0; gx < N; gx++) {
          const x0 = -1.6 + (3.2 * gx) / N, y0 = -1.6 + (3.2 * gy) / N;
          const v00 = grid[gy * (N + 1) + gx], v10 = grid[gy * (N + 1) + gx + 1];
          const v01 = grid[(gy + 1) * (N + 1) + gx], v11 = grid[(gy + 1) * (N + 1) + gx + 1];
          // each of the four edges: emit the crossing point
          const pts = [];
          if ((v00 - L) * (v10 - L) < 0) pts.push([x0 + cell * (L - v00) / (v10 - v00), y0]);
          if ((v01 - L) * (v11 - L) < 0) pts.push([x0 + cell * (L - v01) / (v11 - v01), y0 + cell]);
          if ((v00 - L) * (v01 - L) < 0) pts.push([x0, y0 + cell * (L - v00) / (v01 - v00)]);
          if ((v10 - L) * (v11 - L) < 0) pts.push([x0 + cell, y0 + cell * (L - v10) / (v11 - v10)]);
          if (pts.length === 2) {
            ctx.moveTo(X(pts[0][0]), Y(pts[0][1]));
            ctx.lineTo(X(pts[1][0]), Y(pts[1][1]));
          } else if (pts.length === 4) {
            ctx.moveTo(X(pts[0][0]), Y(pts[0][1])); ctx.lineTo(X(pts[3][0]), Y(pts[3][1]));
            ctx.moveTo(X(pts[1][0]), Y(pts[1][1])); ctx.lineTo(X(pts[2][0]), Y(pts[2][1]));
          }
        }
      }
    }
    ctx.stroke();

    // the two bodies
    const sun = ctx.createRadialGradient(X(X1), Y(0), 0, X(X1), Y(0), 14 + 10 * beat);
    sun.addColorStop(0, `rgba(255,255,248,${0.6 + 0.4 * beat})`);
    sun.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = sun;
    ctx.beginPath(); ctx.arc(X(X1), Y(0), 14 + 10 * beat, 0, TAU); ctx.fill();
    ctx.fillStyle = `rgba(255,250,242,${0.6 + 0.3 * c.high})`;
    ctx.beginPath(); ctx.arc(X(X2), Y(0), 3.5 + 2 * c.high, 0, TAU); ctx.fill();

    // the five Lagrange points: small diamonds, L4/L5 brighter
    for (let i = 0; i < 5; i++) {
      const px = X(LPTS[i][0]), py = Y(LPTS[i][1]);
      const bright = i >= 3 ? 0.6 + 0.3 * beat : 0.4 + 0.2 * beat;
      const s = i >= 3 ? 5 + 2.5 * beat : 4 + 2 * beat;
      ctx.strokeStyle = `rgba(255,252,246,${bright})`;
      ctx.lineWidth = 1.2 + 0.8 * c.high;
      ctx.beginPath();
      ctx.moveTo(px, py - s); ctx.lineTo(px + s, py); ctx.lineTo(px, py + s); ctx.lineTo(px - s, py);
      ctx.closePath(); ctx.stroke();
    }

    // the test particle's drift trail and bead
    if (particle.trail.length > 2) {
      ctx.beginPath();
      const tr = particle.trail;
      for (let k = 0; k < tr.length; k++) {
        const px = X(tr[k][0]), py = Y(tr[k][1]);
        k === 0 ? ctx.moveTo(px, py) : ctx.lineTo(px, py);
      }
      ctx.strokeStyle = `rgba(255,250,240,${0.3 + 0.3 * c.high})`;
      ctx.lineWidth = 1.2 + 1.4 * c.high;
      ctx.stroke();
      const p = tr[tr.length - 1];
      const g = ctx.createRadialGradient(X(p[0]), Y(p[1]), 0, X(p[0]), Y(p[1]), 12);
      g.addColorStop(0, `rgba(255,255,252,${0.6 + 0.4 * beat})`);
      g.addColorStop(1, "rgba(255,240,220,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(X(p[0]), Y(p[1]), 12, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
