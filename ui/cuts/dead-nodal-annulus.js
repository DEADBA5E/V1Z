// dead-nodal-annulus — a drumhead with a hole, its nodal lines drawn as light.
//
// A membrane ringed between radii b and a vibrates in modes
// u(r,θ) = (J_m(kr)Y_m(ka) − Y_m(kr)J_m(ka))·cos(mθ), with k chosen so the
// skin also stands still at the inner rim: J_m(kb)Y_m(ka) = Y_m(kb)J_m(ka).
// Its nodes are m radii through the centre and a few concentric circles
// between the rims. The bass picks m (the radii), the mids the number of
// circles; a drop strikes a high mode. Light on nothing.

const TAU = Math.PI * 2;

// Bessel J_m and Y_m (integer order), by the standard series
const GAMMA = 0.5772156649015329;
const H_ = [0]; for (let i = 1; i <= 200; i++) H_.push(H_[i - 1] + 1 / i);
const FACT = [1]; for (let i = 1; i <= 200; i++) FACT.push(FACT[i - 1] * i);
function Jm(m, x) {
  const half = x / 2;
  let s = 0, term = Math.pow(half, m) / FACT[m];
  for (let k = 0; k < 120; k++) { s += term; term *= -(half * half) / ((k + 1) * (m + k + 1)); }
  return s;
}
function Ym(m, x) {
  const half = x / 2;
  let s = (2 / Math.PI) * Jm(m, x) * (Math.log(half) + GAMMA);
  for (let k = 0; k < m; k++) s -= (FACT[m - k - 1] / FACT[k]) * Math.pow(half, 2 * k - m) / Math.PI;
  for (let k = 0; k < 120; k++) s -= ((k % 2 ? -1 : 1) * (H_[k] + H_[m + k])) / (FACT[k] * FACT[m + k]) * Math.pow(half, 2 * k + m) / Math.PI;
  return s;
}

const RATIO = 0.40; // inner radius / outer radius
const KMAX = 40;

// the eigenvalues of the annulus for a given m, cached (lazily computed)
const eigCache = new Map();
function eigenvalues(m) {
  if (eigCache.has(m)) return eigCache.get(m);
  const b = RATIO, a = 1;
  const F = (k) => Jm(m, k * b) * Ym(m, k * a) - Ym(m, k * b) * Jm(m, k * a);
  const out = [];
  let prev = null, pk = 0;
  const steps = 4000;
  for (let i = 0; i <= steps; i++) {
    const k = 0.5 + (i * (KMAX - 0.5)) / steps;
    const v = F(k);
    if (prev !== null && v !== 0 && prev * v < 0) {
      let lo = pk, hi = k;
      for (let it = 0; it < 60; it++) { const mid = (lo + hi) / 2; if (F(mid) * prev < 0) hi = mid; else lo = mid; }
      out.push((lo + hi) / 2);
      if (out.length >= 6) break;
    }
    prev = v; pk = k;
  }
  eigCache.set(m, out);
  return out;
}

// the radii of the concentric nodal circles for (m, k), cached
const radiiCache = new Map();
function nodalRadii(m, k) {
  const key = m + "," + k.toFixed(4);
  if (radiiCache.has(key)) return radiiCache.get(key);
  const b = RATIO, a = 1;
  const R = (r) => Jm(m, k * r) * Ym(m, k * a) - Ym(m, k * r) * Jm(m, k * a);
  const out = [];
  let prev = null, pr = 0;
  const lo = b + 0.002, hi = a - 0.002;
  for (let i = 0; i <= 1200; i++) {
    const r = lo + (i * (hi - lo)) / 1200;
    const v = R(r);
    if (prev !== null && v !== 0 && prev * v < 0) {
      let x = pr, y = r;
      for (let it = 0; it < 60; it++) { const mid = (x + y) / 2; if (R(mid) * prev < 0) y = mid; else x = mid; }
      out.push((x + y) / 2);
    }
    prev = v; pr = r;
  }
  radiiCache.set(key, out);
  return out;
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

export default {
  name: "dead-nodal-annulus",
  about: "a drumhead with a hole: its nodal lines are m radii and concentric circles between the rims, from the annulus's Bessel–Neumann modes; the bass picks m, the mids the circles",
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
    const Ro = Math.min(w, h) * 0.44;   // outer radius
    const Ri = Ro * RATIO;              // the hole

    // the mode: m radii from the bass, the circles from the mids
    let m = Math.max(0, Math.min(5, Math.round(c.low * 5)));
    let rings = Math.max(0, Math.min(3, Math.round(c.mid * 3)));
    if (m === 0 && rings === 0) rings = 1;
    let flash = 0;
    if (d && d.age < beat * 2) {
      m = 5; rings = 3;
      flash = Math.pow(1 - d.age / (beat * 2), 2);
    }

    const eig = eigenvalues(m);
    const k = eig[Math.min(rings, eig.length - 1)] || eig[0];
    const radii = nodalRadii(m, k);

    const drift = t * 0.16 * (0.4 + 0.6 * c.high);
    const alpha = Math.min(1, (0.5 + 0.5 * c.full) * (0.55 + 0.45 * strike) + 0.4 * flash);

    // the figure batched: m radii (inner to outer rim) and the nodal circles
    const drawFigure = (lw, a) => {
      ctx.beginPath();
      for (let q = 0; q < m; q++) {
        const th = drift + (Math.PI / m) * (q + 0.5);
        const dx = Math.cos(th), dy = Math.sin(th);
        ctx.moveTo(cx + dx * Ri, cy + dy * Ri);
        ctx.lineTo(cx + dx * Ro, cy + dy * Ro);
      }
      for (const rr of radii) {
        const rad = rr * Ro;
        ctx.moveTo(cx + rad, cy); ctx.arc(cx, cy, rad, 0, TAU);
      }
      ctx.strokeStyle = `rgba(255,250,240,${a})`;
      ctx.lineWidth = lw;
      ctx.lineCap = "round";
      ctx.stroke();
    };
    drawFigure(3.2, 0.15 * alpha);
    drawFigure(1.0, 0.85 * alpha);

    // the two rims
    ctx.strokeStyle = `rgba(255,246,232,${0.18 + 0.12 * c.full + 0.35 * flash})`;
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.arc(cx, cy, Ro, 0, TAU);
    ctx.stroke();
    ctx.strokeStyle = `rgba(255,246,232,${0.16 + 0.1 * c.full + 0.3 * flash})`;
    ctx.beginPath();
    ctx.arc(cx, cy, Ri, 0, TAU);
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
