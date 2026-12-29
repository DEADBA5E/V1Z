// dead-laser-chladni-square — a square plate's mode pairs, morphing on the bar.
//
// A square plate rings in degenerate mode pairs (m,n)/(n,m); the sand on its
// face gathers on the lines where the two modes cancel, and those lines are
// the figure a scanned beam plays. Here the beam runs a fixed cycle of real
// Chladni pairs — (1,2), (2,3), (3,4) and on — and each bar morphs from one
// pair into the next, the figure folding continuously from one asterisk into
// another. The highs shake the plate, the kick re-fires the beam's bright
// head, and a drop flashes the frame and pushes the shake wider. The cycle is
// time's, so it turns in silence too. Light on nothing: only the nodal figure
// and the dwelling head are drawn.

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

// The degenerate standing-wave pair of a square plate. Its zero set is the
// nodal figure the sand gathers on.
function field(m, n, x, y, shake) {
  return Math.sin(m * Math.PI * x + shake) * Math.sin(n * Math.PI * y) -
         Math.sin(n * Math.PI * x) * Math.sin(m * Math.PI * y + shake);
}

// March a field over [-1,1]^2 and return the zero-crossing segments, each a
// short piece in plate coordinates, oriented along the cell edge.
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

const SEQ = [[1, 2], [2, 3], [3, 4], [4, 5], [3, 5], [2, 5], [1, 3], [2, 4], [3, 6], [5, 6]];

export default {
  name: "dead-laser-chladni-square",
  about: "a square plate's mode pairs morphing on the bar: a fixed cycle of real (m,n)/(n,m) pairs folds one figure into the next each bar; the highs shake the plate, the drop flashes it wide",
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

    // the cycle advances one pair a bar and morphs smoothly within the bar
    const bar = Math.floor(t / barLen);
    const p = Math.min(1, (t % barLen) / barLen);
    const ease = p * p * (3 - 2 * p);
    const [m0, n0] = SEQ[bar % SEQ.length];
    const [m1, n1] = SEQ[(bar + 1) % SEQ.length];
    // the highs shake the drive; a drop pushes the shake wider for a bar
    let shake = (0.25 + 0.5 * c.high) * Math.sin(t * (2 + 3 * c.high)) + 0.1 * Math.sin(t * 0.7);
    if (d && d.age < barLen) shake *= 1 + 0.8 * Math.sin(Math.PI * Math.min(1, d.age / barLen));

    const f = (x, y) => (1 - ease) * field(m0, n0, x, y, shake) + ease * field(m1, n1, x, y, shake);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.44;
    const N = 88;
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

    // the beam's bright head where it dwells now, riding the figure
    const u = (t * (0.5 + c.full)) % 1;
    const ha = u * TAU;
    const hx = cx + S * Math.sin(m0 * ha + shake) * Math.cos(n1 * ha * 0.5);
    const hy = cy + S * Math.sin(n0 * ha) * Math.cos(m1 * ha * 0.5);
    const pr = Math.max(2, 3 * (1 + strike));
    const g = ctx.createRadialGradient(hx, hy, 0, hx, hy, pr * 6);
    g.addColorStop(0, `rgba(255,253,250,${0.6 + 0.35 * strike})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(hx, hy, pr * 6, 0, TAU); ctx.fill();

    // a drop flashes the frame
    if (d && d.age < beat * 0.5) {
      const flash = Math.pow(1 - d.age / (beat * 0.5), 2);
      ctx.strokeStyle = `rgba(255,252,248,${0.4 * flash})`;
      ctx.lineWidth = 2;
      ctx.strokeRect(cx - S, cy - S, S * 2, S * 2);
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
