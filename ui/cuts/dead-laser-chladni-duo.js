// dead-laser-chladni-duo — two plates side by side, interfering where they meet.
//
// Two square plates sit side by side, each ringing in its own degenerate mode
// pair. Their beams overlap in the gap between them, and where the two
// standing waves cross, the light folds into a new interference figure that is
// neither plate's alone — the nodal lines of the sum, traced across both.
// The bass steps the left plate's pair, the mids the right's, and the highs
// shake the two out of phase. The kick re-fires both heads; a drop swaps the
// two pairs. The pairs also step on the bar, so the two figures keep
// rearranging in silence. Light on nothing: only the two figures and their
// shared interference are drawn.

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

// The degenerate standing-wave pair of a square plate.
function field(m, n, x, y, shake) {
  return Math.sin(m * Math.PI * x + shake) * Math.sin(n * Math.PI * y) -
         Math.sin(n * Math.PI * x) * Math.sin(m * Math.PI * y + shake);
}

// A smooth falloff, 1 at the plate's centre and 0 at its edge.
function mask(d) {
  const s = 1 - d;
  return s < 0 ? 0 : s * s * (3 - 2 * s);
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
  name: "dead-laser-chladni-duo",
  about: "two plates side by side interfering where they meet: the bass steps the left pair, the mids the right, the highs shake them out of phase; the drop swaps the pairs",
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

    // the two pairs step on the bar and with their bands; a drop swaps them
    const bar = Math.floor(t / barLen);
    let ia = (bar + Math.round(c.low * 2)) % SEQ.length;
    let ib = (bar + 1 + Math.round(c.mid * 2)) % SEQ.length;
    if (d && d.age < beat * 0.5) { const tmp = ia; ia = ib; ib = tmp; }
    const [m0, n0] = SEQ[ia];
    const [m1, n1] = SEQ[ib];
    const shakeA = 0.3 * Math.sin(t * 1.1 + c.high * 2);
    const shakeB = 0.3 * Math.sin(t * 1.3 + c.high * 2 + 1.5);

    const PL = 0.45, PR = 0.52;
    const f = (x, y) => {
      const da = Math.hypot(x + PL, y) / PR;
      const db = Math.hypot(x - PL, y) / PR;
      let v = 0;
      if (da <= 1) v += field(m0, n0, (x + PL) / PR, y / PR, shakeA) * mask(da);
      if (db <= 1) v += field(m1, n1, (x - PL) / PR, y / PR, shakeB) * mask(db);
      return v;
    };

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.44;
    const N = 92;
    const segs = nodalSegments(f, N).map(([x0, y0, x1, y1]) => [cx + x0 * S, cy + y0 * S, cx + x1 * S, cy + y1 * S]);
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

    // the two rims and the two dwelling heads
    for (const [px, m, n, shk] of [[-PL, m0, n0, shakeA], [PL, m1, n1, shakeB]]) {
      ctx.beginPath();
      ctx.arc(cx + px * S, cy, PR * S, 0, TAU);
      ctx.strokeStyle = `rgba(255,249,240,${Math.min(1, (0.3 + 0.4 * c.full) * (0.5 + 0.5 * strike))})`;
      ctx.lineWidth = 1.1;
      ctx.stroke();

      const u = (t * (0.4 + c.full)) % 1;
      const ha = u * TAU;
      const hx = cx + px * S + PR * S * 0.5 * Math.cos(ha);
      const hy = cy + PR * S * 0.5 * Math.sin(ha);
      const pr = Math.max(2, 2.6 * (1 + strike));
      const g = ctx.createRadialGradient(hx, hy, 0, hx, hy, pr * 6);
      g.addColorStop(0, `rgba(255,253,250,${0.5 + 0.35 * strike})`);
      g.addColorStop(1, "rgba(255,246,232,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(hx, hy, pr * 6, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
