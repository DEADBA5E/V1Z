// dead-ring-vortex — smoke rings from a cannon: each beat sheds a vortex
// ring, and the leapfrog begins.
//
// A ring seen from the side is two cores of opposite spin carrying each
// other forward at Γ/2πd; a small fast ring catching a large slow one is
// squeezed through it, expands on the far side, and is caught in turn — the
// classic leapfrogging of vortex rings, run here as real point-vortex
// dynamics. The lows fatten the rings as they are shed; a drop fires a salvo
// of three. The rings' own wakes fade behind them.
//
// The sim runs incrementally: the cores live in module state between frames
// and are stepped only the few milliseconds each frame is owed, so a frame
// costs a couple of N² force sweeps over the handful of live rings, not the
// whole nine-second window re-run from nothing.

const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats);
  const e = r.energy, hz = e.hz;
  const at = (tt) => {
    const u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  const nxt = b + 1 < beats.length ? beats[b + 1] : beats[b] + len;
  return { beat: b, phase: b < 0 ? 0 : Math.min(1, (t - beats[b]) / (nxt - beats[b])), bar: find(bars), low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

function lowAt(r, tt) {
  const e = r.energy;
  const u = Math.max(0, Math.min(e.low.length - 1, tt * e.hz));
  const i = Math.floor(u), j = Math.min(e.low.length - 1, i + 1), f = u - i;
  return e.low[i] + (e.low[j] - e.low[i]) * f;
}

// the shed schedule: a ring each beat from the cannon at the left, three on a
// drop; diameters and heights in units of the frame's small side
function shed(r, t0, t1) {
  const out = [];
  for (let b = 0; b < r.beats.length; b++) {
    const bt = r.beats[b];
    if (bt < t0 || bt > t1) continue;
    out.push({ t: bt, d: 0.075 * (0.75 + 0.6 * lowAt(r, bt)), y: 0.5 + (hash(b * 3 + 7) - 0.5) * 0.14 });
  }
  for (const m of r.moments) {
    if (m.kind !== "drop" || m.t < t0 || m.t > t1) continue;
    out.push({ t: m.t + 0.07, d: 0.05, y: 0.42 });
    out.push({ t: m.t + 0.14, d: 0.095, y: 0.5 });
    out.push({ t: m.t + 0.21, d: 0.065, y: 0.58 });
  }
  out.sort((p, q) => p.t - q.t);
  return out;
}

const GAMMA = 0.07;    // set so a ring crosses the frame in about ten seconds
const DT = 1 / 120;    // the sim's own step, independent of the frame rate
const LIFE = 9;        // how long a ring lives before its wake is gone
const SOFT = 1e-3;     // the cores' finite size: v = r/(r² + a²), so a near
                       // passage turns instead of blowing up to a singularity

// persistent sim state, in units of the frame's small side (1 = min(w,h))
let px = [], py = [], pg = [], pborn = [];
let lastT = -1;
// scratch buffers for the integrator
let k1x = new Float64Array(0), k1y = new Float64Array(0);
let k2x = new Float64Array(0), k2y = new Float64Array(0);
let mx = new Float64Array(0), my = new Float64Array(0);

function ensure(n) {
  if (k1x.length >= n) return;
  k1x = new Float64Array(n); k1y = new Float64Array(n);
  k2x = new Float64Array(n); k2y = new Float64Array(n);
  mx = new Float64Array(n); my = new Float64Array(n);
}

function velocity(vx, vy, xs, ys, n) {
  for (let i = 0; i < n; i++) {
    let ux = 0, uy = 0;
    const xi = xs[i], yi = ys[i];
    for (let j = 0; j < n; j++) {
      if (j === i) continue;
      const dx = xi - xs[j], dy = yi - ys[j];
      const r2 = dx * dx + dy * dy + SOFT;
      ux += (-pg[j] * dy) / r2;
      uy += (pg[j] * dx) / r2;
    }
    vx[i] = ux / TAU; vy[i] = uy / TAU;
  }
}

// Heun's method: one sim step of length dt
function step(dt) {
  const n = px.length;
  ensure(n);
  velocity(k1x, k1y, px, py, n);
  for (let i = 0; i < n; i++) { mx[i] = px[i] + k1x[i] * dt; my[i] = py[i] + k1y[i] * dt; }
  velocity(k2x, k2y, mx, my, n);
  for (let i = 0; i < n; i++) { px[i] += (k1x[i] + k2x[i]) * dt * 0.5; py[i] += (k1y[i] + k2y[i]) * dt * 0.5; }
}

function addRing(rn, x0, yc) {
  const dy = rn.y - 0.5;
  px.push(x0); py.push(yc + dy - rn.d / 2); pg.push(GAMMA); pborn.push(rn.t);
  px.push(x0); py.push(yc + dy + rn.d / 2); pg.push(-GAMMA); pborn.push(rn.t);
}

function prune(t) {
  const cutoff = t - LIFE;
  let k = 0;
  for (let i = 0; i < pborn.length; i++) {
    if (pborn[i] >= cutoff) { px[k] = px[i]; py[k] = py[i]; pg[k] = pg[i]; pborn[k] = pborn[i]; k++; }
  }
  px.length = py.length = pg.length = pborn.length = k;
}

// the first frame, a rewind or a long gap: rebuild the window from nothing
function reset(r, t, x0, yc) {
  px.length = py.length = pg.length = pborn.length = 0;
  const t0 = Math.max(0, t - LIFE);
  const rings = shed(r, t0 - 1e-6, t + 1e-6);
  let tt = t0, ni = 0;
  while (tt < t - 1e-9) {
    while (ni < rings.length && rings[ni].t <= tt + 1e-9) { addRing(rings[ni], x0, yc); ni++; }
    const dt = Math.min(DT, t - tt);
    step(dt);
    tt += dt;
  }
  while (ni < rings.length) { addRing(rings[ni], x0, yc); ni++; }
  prune(t);
  lastT = t;
}

export default {
  name: "dead-ring-vortex",
  about: "smoke rings shed on the beat: two cores of opposite spin carry each other, and a small fast ring leaps through a large slow one — the leapfrog, run for real",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const S = Math.min(w, h);
    const x0 = 0.16 * w / S, yc = 0.5 * h / S;

    if (lastT < 0 || t < lastT || t - lastT > 2) {
      reset(r, t, x0, yc);
    } else {
      // step the owed time, shedding rings as their beat arrives
      const news = shed(r, lastT + 1e-6, t);
      let tt = lastT, ni = 0;
      while (tt < t - 1e-9) {
        while (ni < news.length && news[ni].t <= tt + 1e-9) { addRing(news[ni], x0, yc); ni++; }
        const dt = Math.min(DT, t - tt);
        step(dt);
        tt += dt;
      }
      while (ni < news.length) { addRing(news[ni], x0, yc); ni++; }
      prune(t);
      lastT = t;
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    for (let i = 0; i < px.length; i += 2) {
      const age = t - pborn[i];
      if (age < 0) continue;
      const fadeIn = Math.min(1, age / 0.25);
      const fadeOut = Math.max(0, Math.min(1, (LIFE - age) / 2));
      const fade = fadeIn * fadeOut;
      const x1 = px[i] * S, y1 = py[i] * S;
      const x2 = px[i + 1] * S, y2 = py[i + 1] * S;
      const dd = Math.hypot(x2 - x1, y2 - y1);
      const core = Math.max(2.5, dd * 0.16);
      // the torus edge-on: a faint tube round the pair
      ctx.strokeStyle = `rgba(255,253,246,${0.07 * fade})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.ellipse((x1 + x2) / 2, (y1 + y2) / 2, Math.max(core * 1.4, dd * 0.18), dd / 2 + core * 0.7, 0, 0, TAU);
      ctx.stroke();
      // the two cores
      for (let s = 0; s < 2; s++) {
        const x = s ? x2 : x1, y = s ? y2 : y1;
        ctx.strokeStyle = `rgba(255,255,250,${0.5 * fade})`;
        ctx.lineWidth = 1.3;
        ctx.beginPath();
        ctx.arc(x, y, core * (1 + 0.15 * Math.sin(age * 3 + i)), 0, TAU);
        ctx.stroke();
        ctx.fillStyle = `rgba(255,255,250,${0.35 * fade})`;
        ctx.beginPath();
        ctx.arc(x, y, core * 0.28, 0, TAU);
        ctx.fill();
      }
    }

    // the cannon: a small bright mouth where the rings are born
    ctx.strokeStyle = "rgba(255,252,246,0.25)";
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.arc(x0 * S, yc * S, 4 + 3 * Math.pow(1 - c.phase, 2) * (0.4 + 0.6 * c.low), 0, TAU);
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
