// dead-laser-chladni-bessel — a circular plate's Bessel modes.
//
// A circular plate rings in modes whose sand gathers on the nodes of
// J_m(k r)·cos(m θ): m diameters radiating from the centre and concentric
// circles at the zeros of the Bessel function, the rim itself the last nodal
// circle of a clamped plate. A scanned beam plays those lines. The bass steps
// the number of diameters, the mids the number of rings, and the highs roll
// the whole figure round its axis and shimmer the rings. The kick re-fires
// the beam's head and a drop spins the figure a half-turn. The mode count
// also steps on the bar, so the plate turns over in silence. Light on
// nothing: only the diameters, the rings and the dwelling head are drawn.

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
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const FAC = [1, 1, 2, 6, 24, 120, 720, 5040, 40320];

// Bessel function of the first kind, by ascending power series (m is small).
function besselJ(m, x) {
  if (x < 1e-9) return m === 0 ? 1 : 0;
  const x2 = x * x * 0.25;
  let term = Math.pow(x * 0.5, m) / FAC[m];
  let sum = term;
  for (let k = 1; k < 80; k++) {
    term *= -x2 / (k * (k + m));
    sum += term;
    if (Math.abs(term) < 1e-12 * (1 + Math.abs(sum))) break;
  }
  return sum;
}

// The first four zeros of J_m for m = 0..7 (the nodal circles' radii).
const JROOTS = [
  [2.4048, 5.5201, 8.6537, 11.7915],
  [3.8317, 7.0156, 10.1735, 13.3237],
  [5.1356, 8.4172, 11.6198, 14.7960],
  [6.3802, 9.7610, 13.0152, 16.2235],
  [7.5883, 11.0647, 14.3725, 17.6160],
  [8.7715, 12.3386, 15.7002, 18.9801],
  [9.9361, 13.5893, 17.0038, 20.3208],
  [11.0864, 14.8213, 18.2876, 21.6415],
];

// March a field over [-1,1]^2 and return zero-crossing segments in those
// coordinates; a keep() test drops the segments outside the plate.
function nodalSegments(f, N, keep) {
  const grid = new Float32Array((N + 1) * (N + 1));
  for (let iy = 0; iy <= N; iy++) {
    const y = (iy / N) * 2 - 1;
    for (let ix = 0; ix <= N; ix++) grid[iy * (N + 1) + ix] = f((ix / N) * 2 - 1, y);
  }
  const segs = [];
  const cell = 2 / N;
  const push = (x0, y0, x1, y1) => { if (keep((x0 + x1) / 2, (y0 + y1) / 2)) segs.push([x0, y0, x1, y1]); };
  for (let iy = 0; iy <= N; iy++) {
    const y = (iy / N) * 2 - 1;
    for (let ix = 1; ix <= N; ix++) {
      const pv = grid[iy * (N + 1) + ix - 1], v = grid[iy * (N + 1) + ix];
      if ((pv < 0) !== (v < 0)) {
        const x0 = ((ix - 1) / N) * 2 - 1, x1 = (ix / N) * 2 - 1;
        const x = x0 + (x1 - x0) * (Math.abs(pv) / (Math.abs(pv) + Math.abs(v)));
        push(x - cell * 0.5, y, x + cell * 0.5, y);
      }
    }
  }
  for (let ix = 0; ix <= N; ix++) {
    const x = (ix / N) * 2 - 1;
    for (let iy = 1; iy <= N; iy++) {
      const pv = grid[(iy - 1) * (N + 1) + ix], v = grid[iy * (N + 1) + ix];
      if ((pv < 0) !== (v < 0)) {
        const y0 = ((iy - 1) / N) * 2 - 1, y1 = (iy / N) * 2 - 1;
        const y = y0 + (y1 - y0) * (Math.abs(pv) / (Math.abs(pv) + Math.abs(v)));
        push(x, y - cell * 0.5, x, y + cell * 0.5);
      }
    }
  }
  return segs;
}

export default {
  name: "dead-laser-chladni-bessel",
  about: "a circular plate's Bessel modes: the bass steps the diameters, the mids the rings, the highs roll and shimmer the figure; the mode count also steps on the bar, and the drop spins it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const barLen = beat * 4;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the mode: diameters stepped by the bar and the bass, rings by the mids
    const m = 1 + ((Math.floor(t / barLen) + Math.round(c.low * 2)) % 8);
    const n = 1 + ((Math.floor(t / (barLen * 3)) + Math.round(c.mid * 2)) % 4);
    const root = JROOTS[m - 1][n - 1];
    // the highs roll the figure; a drop adds a half-turn over a bar
    let rot = t * 0.3 + c.high * 2.5 * Math.sin(t * 1.4);
    if (d && d.age < barLen) rot += Math.PI * (1 - Math.cos(Math.PI * Math.min(1, d.age / barLen)));

    const f = (x, y) => {
      const rr = Math.hypot(x, y);
      const th = Math.atan2(y, x) + rot;
      return besselJ(m, root * rr) * Math.cos(m * th);
    };

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.44;
    const N = 88;
    const segs = nodalSegments(f, N, (x, y) => Math.hypot(x, y) <= 1.0)
      .map(([x0, y0, x1, y1]) => [cx + x0 * S, cy + y0 * S, cx + x1 * S, cy + y1 * S]);
    const cell = (S * 2) / N;

    const ink = Math.min(1, 0.4 + 0.6 * c.full);
    const alpha = Math.min(1, (0.5 + 0.5 * c.full) * (0.6 + 0.4 * strike));
    for (const [lw, a, col] of [[cell * 2.6, alpha * 0.18, "255,240,224"], [cell * 1.1, alpha * 0.85, "255,251,244"]]) {
      ctx.beginPath();
      for (const [x0, y0, x1, y1] of segs) { ctx.moveTo(x0, y0); ctx.lineTo(x1, y1); }
      ctx.strokeStyle = `rgba(${col},${a})`;
      ctx.lineWidth = lw;
      ctx.lineCap = "round";
      ctx.stroke();
    }
    ctx.lineCap = "butt";

    // the plate's rim: a bright nodal circle
    ctx.beginPath();
    ctx.arc(cx, cy, S, 0, TAU);
    ctx.strokeStyle = `rgba(255,249,240,${Math.min(1, (0.35 + 0.5 * c.low) * (0.6 + 0.4 * strike))})`;
    ctx.lineWidth = Math.max(0.9, 1.4 + 2 * strike);
    ctx.stroke();

    // the beam's bright head, riding one ring
    const u = (t * (0.4 + c.full)) % 1;
    const ha = u * TAU;
    const rr = S * (0.4 + 0.4 * c.mid);
    const hx = cx + rr * Math.cos(ha + rot), hy = cy + rr * Math.sin(ha + rot);
    const pr = Math.max(2, 3 * (1 + strike));
    const g = ctx.createRadialGradient(hx, hy, 0, hx, hy, pr * 6);
    g.addColorStop(0, `rgba(255,253,250,${0.6 + 0.35 * strike})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(hx, hy, pr * 6, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
