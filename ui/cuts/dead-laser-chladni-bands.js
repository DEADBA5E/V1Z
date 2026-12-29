// dead-laser-chladni-bands — the mode stepped by the track's three energy bands.
//
// The plate's mode is not read continuously off the music but stepped: the
// bass steps the mode number m, the mids step n, the highs step the detune,
// each held for a whole bar and then snapped to the next reading. A scanned
// beam plays the stepped figure, and the snap itself flashes a bright edge
// round the plate, the way a galvo slams to a new position. The bar counter
// advances which of the stepped modes is shown, so the plate keeps stepping
// through its modes in silence too; the bands only choose where each step
// lands. The kick re-fires the beam's head. Light on nothing: only the nodal
// figure, the step flash and the dwelling head are drawn.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined (with at() for a past instant) ---
function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  let lo = 0, hi = beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (beats[m] <= t) lo = m + 1; else hi = m; }
  const b = lo - 1;
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  const at = (tt) => {
    const uu = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const ii = Math.floor(uu), jj = Math.min(e.full.length - 1, ii + 1), ff = uu - ii;
    return (a) => a[ii] + (a[jj] - a[ii]) * ff;
  };
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full), at };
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

export default {
  name: "dead-laser-chladni-bands",
  about: "the mode stepped by the track's three energy bands, held a bar and snapped: the bass steps m, the mids n, the highs the detune; the bar counter advances the walk, and the snap flashes",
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

    // each band steps one dimension, read at the bar's start and held for the
    // bar; the bar counter advances the walk so it steps in silence too
    const bar = Math.floor(t / barLen);
    const atBar = c.at(bar * barLen);
    const lowStep = Math.round(atBar(r.energy.low) * 4);
    const midStep = Math.round(atBar(r.energy.mid) * 4);
    const highStep = Math.round(atBar(r.energy.high) * 2);
    let m = 1 + ((lowStep + bar) % 5);
    let n = 2 + ((midStep + Math.floor(bar / 2)) % 4);
    if (m === n) m = (m % 5) + 1;
    const shake = 0.25 * highStep * Math.sin(t * (2 + highStep)) + 0.12 * Math.sin(t * 0.7);

    const f = (x, y) => field(m, n, x, y, shake);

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

    // the step flash at the bar's start, as the galvo slams to the new mode
    const barPhase = (t - bar * barLen) / barLen;
    const flash = Math.pow(1 - Math.min(1, barPhase * 4), 2);
    ctx.strokeStyle = `rgba(255,252,248,${0.45 * flash})`;
    ctx.lineWidth = 2;
    ctx.strokeRect(cx - S, cy - S, S * 2, S * 2);

    // the beam's bright head
    const u = (t * (0.5 + c.full)) % 1;
    const ha = u * TAU;
    const hx = cx + S * Math.sin(m * ha + shake) * Math.cos(n * ha * 0.5);
    const hy = cy + S * Math.sin(n * ha) * Math.cos(m * ha * 0.5);
    const pr = Math.max(2, 3 * (1 + strike));
    const g = ctx.createRadialGradient(hx, hy, 0, hx, hy, pr * 6);
    g.addColorStop(0, `rgba(255,253,250,${0.6 + 0.35 * strike})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(hx, hy, pr * 6, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
