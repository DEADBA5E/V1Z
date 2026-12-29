// dead-ring-tank — a ripple tank: two needles tap on the beat and the real
// wave equation does the rest.
//
// The dish is a thin grid run at a stable CFL number, its edges sponged so
// the walls never answer. On every beat the two needles touch the surface
// together, and their rings spread, cross, and stand as fringes — the same
// two-source interference figure a physics bench shows. The lows set how
// hard the pair taps, the highs a third needle off the axis every fourth
// beat; a drop slams all three at once. Only the crests are lit; the scene
// shows through the troughs.

const W = 160, H = 90, N = W * H;
const C2 = 0.25;              // the CFL number: c^2 in cells^2 per step^2
const DAMP = 0.9965;          // the water's own loss
const RATE = 30;              // steps a second

let h = new Float32Array(N), v = new Float32Array(N);
let mask = null;
let last = -1, owed = 0, taps = null, tapAt = 0, dish = null, pixels = null;

function sponge() {
  if (mask) return mask;
  mask = new Float32Array(N);
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const d = Math.min(x, y, W - 1 - x, H - 1 - y);
      mask[y * W + x] = d >= 7 ? 1 : 0.88 + 0.016 * d;
    }
  }
  return mask;
}

function step() {
  const m = sponge();
  for (let y = 1; y < H - 1; y++) {
    const at = y * W;
    for (let x = 1; x < W - 1; x++) {
      const i = at + x;
      v[i] += C2 * (h[i - 1] + h[i + 1] + h[i - W] + h[i + W] - 4 * h[i]);
    }
  }
  for (let i = 0; i < N; i++) { v[i] *= DAMP * m[i]; h[i] += v[i]; }
}

function lowAt(r, t) {
  const e = r && r.energy;
  if (!e || !e.low || !e.low.length) return 0.4;
  const u = Math.max(0, Math.min(e.low.length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e.low.length - 1, i + 1);
  return e.low[i] + (e.low[j] - e.low[i]) * (u - i);
}

function highAt(r, t) {
  const e = r && r.energy;
  if (!e || !e.high || !e.high.length) return 0.4;
  const u = Math.max(0, Math.min(e.high.length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e.high.length - 1, i + 1);
  return e.high[i] + (e.high[j] - e.high[i]) * (u - i);
}

// the tap schedule from t0 to t1: every beat the two needles, every fourth
// beat the third, every drop all three at double strength
function schedule(r, t0, t1) {
  const out = [];
  const ax = Math.round(W * 0.35), ay = Math.round(H * 0.5);
  const bx = Math.round(W * 0.65), by = Math.round(H * 0.5);
  const cx = Math.round(W * 0.5), cy = Math.round(H * 0.28);
  for (let b = 0; b < r.beats.length; b++) {
    const bt = r.beats[b];
    if (bt < t0 || bt > t1) continue;
    const low = lowAt(r, bt);
    const amp = 0.7 + 0.9 * low;
    out.push({ t: bt, x: ax, y: ay, a: amp });
    out.push({ t: bt, x: bx, y: by, a: amp });
    if (b % 4 === 2) out.push({ t: bt, x: cx, y: cy, a: 0.5 + 0.9 * highAt(r, bt) });
  }
  for (const m of r.moments) {
    if (m.kind !== "drop" || m.t < t0 || m.t > t1) continue;
    out.push({ t: m.t, x: ax, y: ay, a: 2.2 });
    out.push({ t: m.t, x: bx, y: by, a: 2.2 });
    out.push({ t: m.t, x: cx, y: cy, a: 2.2 });
  }
  out.sort((p, q) => p.t - q.t);
  return out;
}

function tap(x, y, a) {
  for (let dy = -2; dy <= 2; dy++) {
    for (let dx = -2; dx <= 2; dx++) {
      const i = (y + dy) * W + (x + dx);
      h[i] += a * Math.exp(-(dx * dx + dy * dy) / 2.2);
    }
  }
}

export default {
  name: "dead-ring-tank",
  about: "a ripple tank: two needles tap on the beat, their rings cross and stand as fringes — the two-source interference figure, run for real; a drop slams all three",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h: hh } = shape;
    // a fresh dish on the first frame, a rewind, or a long gap: run the last
    // six seconds in, so the picture at any t — including the manager's
    // thumbnail — already holds the full two-source interference figure
    if (last < 0 || t < last || t - last > 2) {
      h.fill(0); v.fill(0);
      const t0 = Math.max(0, t - 6);
      taps = schedule(r, t0 - 0.001, t + 0.001);
      tapAt = 0;
      owed = 0;
      let tt = t0;
      const dt = 1 / RATE;
      while (tt < t) {
        while (tapAt < taps.length && taps[tapAt].t <= tt) { tap(taps[tapAt].x, taps[tapAt].y, taps[tapAt].a); tapAt++; }
        step();
        tt += dt;
      }
    } else {
      owed += (t - last) * RATE;
      const nsteps = Math.min(3, owed | 0);
      owed = Math.min(owed - nsteps, 1);
      const t0 = t - nsteps / RATE;
      for (let s = 0; s < nsteps; s++) {
        const tt = t0 + s / RATE;
        while (tapAt < taps.length && taps[tapAt].t <= tt) { tap(taps[tapAt].x, taps[tapAt].y, taps[tapAt].a); tapAt++; }
        step();
      }
      // keep the schedule full ahead of the playhead
      if (taps && tapAt >= taps.length - 8) {
        const more = schedule(r, t, t + 4);
        taps = taps.slice(tapAt).concat(more);
        tapAt = 0;
      }
    }
    last = t;

    if (!dish) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(W, H) : Object.assign(document.createElement("canvas"), { width: W, height: H });
      pixels = dish.getContext("2d").createImageData(W, H);
    }
    const px = pixels.data;
    for (let i = 0, o = 0; i < N; i++, o += 4) {
      const x = h[i];
      const v2 = x * x;
      const crest = x > 0 ? v2 : v2 * 0.35;
      const a = Math.min(1, crest * 9);
      px[o] = 255;
      px[o + 1] = 252;
      px[o + 2] = 246;
      px[o + 3] = 255 * a;
    }
    dish.getContext("2d").putImageData(pixels, 0, 0);

    ctx.clearRect(0, 0, w, hh);
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(dish, 0, 0, w, hh);
  },
};
