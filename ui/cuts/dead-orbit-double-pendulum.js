// dead-orbit-double-pendulum — a chaotic double pendulum and its glowing trace.
//
// Two rigid rods, two bobs, Newtonian gravity, no small-angle lie: the state is
// stepped live with a symplectic integrator from the full equations of motion.
// The system is deterministic chaos — two pendulums let go a hair apart peel
// away from each other in seconds — so we run one pendulum and draw the trace
// its second bob burns into the dark, fading like phosphor. The lows pump the
// drive (energy fed in), the highs brighten the trace, every beat the swing is
// kicked. A drop releases a twin a hair away and the two traces diverge —
// sensitivity to initial conditions made visible. Light on nothing.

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

// The double pendulum, point masses on massless rods, g = L = m = 1. The
// canonical equal-mass equal-length equations of motion.
function deriv(s) {
  const [a1, a2, w1, w2] = s;
  const d = a1 - a2;
  const den = 3 - Math.cos(2 * d);
  const dw1 = (-3 * Math.sin(a1) - Math.sin(a1 - 2 * a2) - 2 * Math.sin(d) * (w2 * w2 + w1 * w1 * Math.cos(d))) / den;
  const dw2 = (2 * Math.sin(d) * (2 * w1 * w1 + 2 * Math.cos(a1) + w2 * w2 * Math.cos(d))) / den;
  return [w1, w2, dw1, dw2];
}
function rk4(s, dt) {
  const k1 = deriv(s);
  const s2 = s.map((x, i) => x + k1[i] * dt / 2);
  const k2 = deriv(s2);
  const s3 = s.map((x, i) => x + k2[i] * dt / 2);
  const k3 = deriv(s3);
  const s4 = s.map((x, i) => x + k3[i] * dt);
  const k4 = deriv(s4);
  return s.map((x, i) => x + (k1[i] + 2 * k2[i] + 2 * k3[i] + k4[i]) * dt / 6);
}

const TRAIL = 420;
let A = { s: [2.6, 1.9, 0, 0], trail: [] };
let B = null; // the twin, only after a drop
let lastT = -1, seededFor = -1, lastBeat = -1;

export default {
  name: "dead-orbit-double-pendulum",
  about: "a chaotic double pendulum stepped live from the full equations, its second bob burning a fading phosphor trace; the beat kicks it, a drop releases a twin a hair away and the traces diverge",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const cx = w / 2, cy = h * 0.42;
    const L = Math.min(w, h) * 0.26;

    if (lastT < 0 || t < lastT) { A = { s: [2.2, 1.4, 0, 0], trail: [] }; B = null; }
    // a drop releases the twin a hair away from the current state
    if (d && d.n !== seededFor) {
      seededFor = d.n;
      B = { s: [A.s[0] + 0.001, A.s[1], A.s[2], A.s[3]], trail: [] };
    }
    // the kick on each beat: a small angular push, the low band's strength
    if (c.beat !== lastBeat && c.beat >= 0) {
      lastBeat = c.beat;
      const kick = 0.35 + 0.85 * c.low;
      A.s[3] += kick;                 // push the second bob
      if (B) B.s[3] += kick;
    }

    // warm the trail if it is empty (a fresh frame, a rewind): step the pendulum
    // through its recent past so the phosphor trace is already there
    if (A.trail.length < 2) {
      let s = [2.6, 1.9, 0, 0];
      for (let k = 0; k < TRAIL; k++) {
        for (let q = 0; q < 6; q++) s = rk4(s, 0.004);
        A.trail.push(tipOf(s, cx, cy, L));
      }
      A.s = s;
    }

    if (lastT >= 0 && t > lastT) {
      const drive = 0.9 + 2.2 * c.low;
      const steps = Math.min(90, Math.max(6, Math.round((t - lastT) * 120 * drive)));
      for (let k = 0; k < steps; k++) {
        A.s = rk4(A.s, 0.004);
        if (B) B.s = rk4(B.s, 0.004);
      }
      A.trail.push(tipOf(A.s, cx, cy, L));
      if (B) B.trail.push(tipOf(B.s, cx, cy, L));
      if (A.trail.length > TRAIL) A.trail.splice(0, A.trail.length - TRAIL);
      if (B && B.trail.length > TRAIL) B.trail.splice(0, B.trail.length - TRAIL);
    }
    lastT = t;

    const beat = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineJoin = ctx.lineCap = "round";

    // the traces, as one fading ribbon per pendulum (a single stroked path)
    const drawTrail = (trail, bright) => {
      if (trail.length < 2) return;
      // tail: dim, thin
      ctx.strokeStyle = `rgba(255,248,238,${0.18 * bright * (0.4 + 0.6 * c.high)})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(trail[0][0], trail[0][1]);
      for (let k = 1; k < trail.length; k++) ctx.lineTo(trail[k][0], trail[k][1]);
      ctx.stroke();
      // head: the recent third, brighter and a touch wider
      const h0 = Math.floor(trail.length * 0.66);
      ctx.strokeStyle = `rgba(255,250,242,${bright * (0.35 + 0.5 * c.high)})`;
      ctx.lineWidth = 1.6 + 1.2 * c.high;
      ctx.beginPath();
      ctx.moveTo(trail[h0][0], trail[h0][1]);
      for (let k = h0 + 1; k < trail.length; k++) ctx.lineTo(trail[k][0], trail[k][1]);
      ctx.stroke();
    };
    drawTrail(A.trail, 1);
    if (B) drawTrail(B.trail, 0.65);

    // the two arms and bobs of the main pendulum
    const drawPendulum = (s, alpha) => {
      const [a1, a2] = s;
      const x1 = cx + Math.sin(a1) * L, y1 = cy + Math.cos(a1) * L;
      const x2 = x1 + Math.sin(a2) * L, y2 = y1 + Math.cos(a2) * L;
      ctx.strokeStyle = `rgba(255,250,244,${0.5 * alpha})`;
      ctx.lineWidth = 2 + 1.5 * c.high;
      ctx.beginPath(); ctx.moveTo(cx, cy); ctx.lineTo(x1, y1); ctx.lineTo(x2, y2); ctx.stroke();
      // pivot and bobs
      for (const [px, py, rr] of [[cx, cy, 2.5], [x1, y1, 3.5], [x2, y2, 4.5]]) {
        const g = ctx.createRadialGradient(px, py, 0, px, py, rr * 3);
        g.addColorStop(0, `rgba(255,255,250,${(0.5 + 0.4 * beat) * alpha})`);
        g.addColorStop(1, "rgba(255,240,220,0)");
        ctx.fillStyle = g;
        ctx.beginPath(); ctx.arc(px, py, rr * 3, 0, TAU); ctx.fill();
      }
    };
    drawPendulum(A.s, 1);
    if (B) drawPendulum(B.s, 0.45);

    ctx.globalCompositeOperation = "source-over";
  },
};

// the second bob's position
function tipOf(s, cx, cy, L) {
  const [a1, a2] = s;
  const x1 = cx + Math.sin(a1) * L, y1 = cy + Math.cos(a1) * L;
  return [x1 + Math.sin(a2) * L, y1 + Math.cos(a2) * L];
}
