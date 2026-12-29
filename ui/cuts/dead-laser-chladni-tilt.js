// dead-laser-chladni-tilt — a plate tilted in space, its nodal lines lifted by amplitude.
//
// The plate is no longer flat to the frame: it hangs tilted in the room, and
// the scanned beam plays its nodal figure on that tilted face. Each line is
// lifted off the plate by how hard the plate is ringing there — the gradient
// of the standing wave — so the figure rises into a shallow relief and, as
// the plate slowly precesses, the lines rise and fall past each other in
// perspective. The mode pair morphs on the bar, the bass rocks the plate's
// tilt, the mids yaw it, and the highs make the relief ripple. The kick
// re-fires the beam's head; a drop throws the tilt wide and lets it settle.
// Tilt and morph are time's, so the plate turns in silence. Light on
// nothing: only the lifted nodal figure and the tilted rim are drawn.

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

function field(m, n, x, y, shake) {
  return Math.sin(m * Math.PI * x + shake) * Math.sin(n * Math.PI * y) -
         Math.sin(n * Math.PI * x) * Math.sin(m * Math.PI * y + shake);
}

function nodalSegments(f, N) {
  const grid = new Float32Array((N + 1) * (N + 1));
  for (let iy = 0; iy <= N; iy++) {
    const y = (iy / N) * 2 - 1;
    for (let ix = 0; ix <= N; ix++) grid[iy * (N + 1) + ix] = f((ix / N) * 2 - 1, y);
  }
  const segs = [];
  const cell = 2 / N;
  for (let iy = 0; iy <= N; iy++) {
    const y = (iy / N) * 2 - 1;
    for (let ix = 1; ix <= N; ix++) {
      const pv = grid[iy * (N + 1) + ix - 1], v = grid[iy * (N + 1) + ix];
      if ((pv < 0) !== (v < 0)) {
        const x0 = ((ix - 1) / N) * 2 - 1, x1 = (ix / N) * 2 - 1;
        const x = x0 + (x1 - x0) * (Math.abs(pv) / (Math.abs(pv) + Math.abs(v)));
        segs.push([x - cell * 0.5, y, x + cell * 0.5, y]);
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
        segs.push([x, y - cell * 0.5, x, y + cell * 0.5]);
      }
    }
  }
  return segs;
}

const SEQ = [[1, 2], [2, 3], [3, 4], [4, 5], [3, 5], [2, 5], [1, 3], [2, 4]];

export default {
  name: "dead-laser-chladni-tilt",
  about: "a plate tilted in space with its nodal lines lifted by amplitude: the bass rocks the tilt, the mids yaw it, the highs ripple the relief; the drop throws the tilt wide",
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

    // the pair morphs on the bar
    const bar = Math.floor(t / barLen);
    const p = Math.min(1, (t % barLen) / barLen);
    const ease = p * p * (3 - 2 * p);
    const [m0, n0] = SEQ[bar % SEQ.length], [m1, n1] = SEQ[(bar + 1) % SEQ.length];
    const shake = 0.3 * Math.sin(t * 1.2 + c.high * 2);
    const f = (x, y) => (1 - ease) * field(m0, n0, x, y, shake) + ease * field(m1, n1, x, y, shake);

    // the tilt: the bass rocks it, the mids yaw it, a drop throws it wide
    let rx = 0.55 + 0.3 * Math.sin(t * 0.3 + c.low * 1.5);
    let ry = t * 0.12 + 0.4 * c.mid * Math.sin(t * 0.4);
    if (d && d.age < barLen) {
      const kick = Math.sin(Math.PI * Math.min(1, d.age / barLen));
      rx += 0.7 * kick;
      ry += 0.8 * kick;
    }

    const D = 3.4;      // camera distance in plate units
    const LIFT = 0.5;   // how far the lines rise at full amplitude
    const eps = 0.06;
    const liftAt = (x, y) => Math.hypot(f(x + eps, y) - f(x - eps, y), f(x, y + eps) - f(x, y - eps)) / (2 * eps);
    const project = (x, y, z) => {
      let y1 = y * Math.cos(rx) - z * Math.sin(rx);
      let z1 = y * Math.sin(rx) + z * Math.cos(rx);
      let x2 = x * Math.cos(ry) + z1 * Math.sin(ry);
      let z2 = -x * Math.sin(ry) + z1 * Math.cos(ry);
      const s = D / (D - z2);
      return [x2 * s, y1 * s];
    };

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.44;
    const N = 84;
    const segs = [];
    for (const [x0, y0, x1, y1] of nodalSegments(f, N)) {
      const z0 = Math.min(LIFT, liftAt(x0, y0) * 0.06);
      const z1 = Math.min(LIFT, liftAt(x1, y1) * 0.06);
      const q0 = project(x0, y0, z0), q1 = project(x1, y1, z1);
      segs.push([cx + q0[0] * S, cy + q0[1] * S, cx + q1[0] * S, cy + q1[1] * S]);
    }
    const cell = (S * 2) / N;

    const ink = Math.min(1, 0.4 + 0.6 * c.full);
    const alpha = Math.min(1, (0.5 + 0.5 * c.full) * (0.6 + 0.4 * strike));
    for (const [lw, a, col] of [[cell * 2.6, alpha * 0.16, "255,240,224"], [cell * 1.1, alpha * 0.8, "255,251,244"]]) {
      ctx.beginPath();
      for (const [x0, y0, x1, y1] of segs) { ctx.moveTo(x0, y0); ctx.lineTo(x1, y1); }
      ctx.strokeStyle = `rgba(${col},${a})`;
      ctx.lineWidth = lw;
      ctx.lineCap = "round";
      ctx.stroke();
    }
    ctx.lineCap = "butt";

    // the tilted rim: the square's four edges, projected
    const K = 20;
    ctx.beginPath();
    const rim = [];
    for (let k = 0; k <= K; k++) { const q = k / K; rim.push(project(-1 + 2 * q, -1, 0)); }
    for (let k = 0; k <= K; k++) { const q = k / K; rim.push(project(1, -1 + 2 * q, 0)); }
    for (let k = 0; k <= K; k++) { const q = k / K; rim.push(project(1 - 2 * q, 1, 0)); }
    for (let k = 0; k <= K; k++) { const q = k / K; rim.push(project(-1, 1 - 2 * q, 0)); }
    for (let i = 0; i < rim.length; i++) {
      const [px, py] = rim[i];
      const sx = cx + px * S, sy = cy + py * S;
      if (i === 0) ctx.moveTo(sx, sy); else ctx.lineTo(sx, sy);
    }
    ctx.strokeStyle = `rgba(255,249,240,${Math.min(1, (0.35 + 0.5 * c.low) * (0.6 + 0.4 * strike))})`;
    ctx.lineWidth = Math.max(0.9, 1.4 + 2 * strike);
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
