// dead-tape-flange — a flanger's comb filter, the tape effect made visible.
//
// Two copies of the track, one delayed a fraction of a millisecond, add up and
// cancel at a comb of frequencies: notches at every odd multiple of 1/(2τ).
// Sweep the delay τ and the notches glide through the spectrum — the
// jet-plane whoosh of two tape machines, one flange-slowed. Here the track's
// spectrum (its three bands as gaussian humps) is drawn as a filled shape over
// a log frequency axis, and the comb carves the notches out of it, sweeping
// with an LFO the mids set. A drop races the delay through its whole range,
// the notches whooshing up the spectrum, then it settles. Light on nothing:
// only the spectrum and its carved notches.

const TAU = Math.PI * 2;
const FMIN = 30, FMAX = 16000; // the log frequency axis

function fToX(f, x0, x1) {
  return x0 + (Math.log(f / FMIN) / Math.log(FMAX / FMIN)) * (x1 - x0);
}

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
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

// the track's spectrum: its three bands as gaussian humps on the log axis
function specAt(f, c) {
  const g = (fc, wd) => Math.exp(-Math.pow(Math.log(f / fc) / wd, 2));
  return c.full * (0.2 + 1.7 * c.low * g(90, 1.15) + 1.15 * c.mid * g(900, 1.1) + 0.95 * c.high * g(5000, 1.25));
}

let last = -1, lfo = 0;

export default {
  name: "dead-tape-flange",
  about: "a flanger's comb filter: the track's spectrum with notches at every odd multiple of 1/(2τ), the delay sweeping so the notches glide through it; a drop races them up the spectrum",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const x0 = w * 0.06, x1 = w * 0.94, base = h * 0.86, amp = h * 0.66;
    const dt0 = last < 0 || t < last || t - last > 1 ? 0 : t - last;
    last = t;

    // the delay τ in milliseconds: an LFO the mids set, or a drop's full sweep
    lfo += dt0 * (0.3 + 0.9 * c.mid);
    let tauMs;
    if (d && d.age < 1.3) tauMs = 6 + 5 * Math.sin(TAU * 3 * (d.age / 1.3));
    else tauMs = 5.5 + 3.5 * Math.sin(lfo);
    const tau = tauMs / 1000; // seconds

    // the notched spectrum: height = S(f) · |cos(π f τ)|, sampled over the log axis
    const M = 240;
    ctx.beginPath();
    ctx.moveTo(x0, base);
    for (let k = 0; k <= M; k++) {
      const f = FMIN * Math.pow(FMAX / FMIN, k / M);
      const x = fToX(f, x0, x1);
      const y = base - amp * specAt(f, c) * Math.abs(Math.cos(Math.PI * f * tau));
      ctx.lineTo(x, y);
    }
    ctx.lineTo(x1, base);
    ctx.closePath();
    ctx.fillStyle = "rgba(255,251,244,0.26)";
    ctx.fill();

    // the bright top edge and a baseline
    ctx.beginPath();
    for (let k = 0; k <= M; k++) {
      const f = FMIN * Math.pow(FMAX / FMIN, k / M);
      const x = fToX(f, x0, x1);
      const y = base - amp * specAt(f, c) * Math.abs(Math.cos(Math.PI * f * tau));
      if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = "rgba(255,253,248,0.8)";
    ctx.lineWidth = 2.5;
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(x0, base); ctx.lineTo(x1, base);
    ctx.strokeStyle = "rgba(255,252,246,0.4)";
    ctx.lineWidth = 2;
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
