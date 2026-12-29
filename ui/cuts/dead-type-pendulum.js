// dead-type-pendulum — the word as a pendulum wave: letters that hang, swing
// out of phase, and find each other again.
//
// Hang the word's letters from a rail like the pendulum-wave toy: letter k
// swings at a frequency of (N+k)/N cycles per rephasing, so right after the
// drop they all start together, drift into a standing wave of phase, shimmer
// through every rational figure between, and arrive back in step exactly on
// the next drop — the aliasing of N coupled oscillators, which is also what
// a wheel on film does under a shutter. Between drops each letter rocks on
// its own pivot; the kick gives the whole wave a shove. Light on nothing:
// only the swinging letters are drawn, the scene shows between them.

const TAU = Math.PI * 2;
const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';
const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();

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

export default {
  name: "dead-type-pendulum",
  about: "the word as a pendulum wave: each letter swings a hair faster than the one before, so they scatter into interference figures and rejoin exactly on the next drop",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const text = [...word()];
    const N = text.length;
    ctx.clearRect(0, 0, w, h);

    // the rephasing period: the run between two drops (16 bars in the harness;
    // whatever the track gives on air), so the wave closes exactly on the drop
    const beat = 60 / r.bpm;
    const drops = r.moments.filter((m) => m.kind === "drop");
    let period = 16 * 4 * beat, t0 = 0;
    for (let i = 0; i < drops.length; i++) {
      if (drops[i].t <= t) { t0 = drops[i].t; if (i + 1 < drops.length) period = drops[i + 1].t - drops[i].t; }
      else if (i > 0) break;
    }
    const u = Math.min(1, (t - t0) / period);            // 0 at the drop, 1 at the next
    const d = lastDrop(r, t);

    // geometry: one line of type, hung from a rail a third down the frame
    const wide = Math.min(w * 0.86, h * 2.6);
    const px = Math.min(h * 0.30, wide / (N * 0.66));
    ctx.font = `${px}px ${FACE}`;
    ctx.textBaseline = "middle";
    ctx.textAlign = "center";
    let total = 0;
    const widths = text.map((l) => { const wd = ctx.measureText(l).width; total += wd; return wd; });
    const gap = (wide - total) / Math.max(1, N - 1);

    const railY = h * 0.30;
    const L = h * 0.34;                                   // the strings' length
    // the swing: amplitude follows the mids, with a shove on the kick and a
    // big one off the drop, all damped like a real pendulum
    const strike = Math.pow(1 - c.phase, 2);
    const shove = d ? Math.exp(-d.age * 1.1) : 0;
    const amp = (0.10 + 0.16 * c.mid + 0.10 * strike + 0.35 * shove);

    // the rail
    ctx.strokeStyle = "rgba(255,250,242,0.22)";
    ctx.lineWidth = Math.max(1, h * 0.002);
    ctx.beginPath();
    ctx.moveTo(w * 0.06, railY);
    ctx.lineTo(w * 0.94, railY);
    ctx.stroke();

    let x = (w - wide) / 2;
    ctx.lineWidth = Math.max(0.8, h * 0.0012);
    for (let k = 0; k < N; k++) {
      const cx = x + widths[k] / 2;
      // letter k makes (K0+k) full swings per period: the pendulum wave
      const K0 = N * 2;
      const th = amp * Math.sin(TAU * (K0 + k) * u);
      const lx = cx + Math.sin(th) * L;
      const ly = railY + Math.cos(th) * L;
      // the string
      ctx.strokeStyle = `rgba(255,250,242,${(0.10 + 0.10 * Math.abs(th) / (amp + 1e-6)).toFixed(3)})`;
      ctx.beginPath(); ctx.moveTo(cx, railY); ctx.lineTo(lx, ly); ctx.stroke();
      // the letter on the string's end, hanging upright, brighter at the
      // swing's extremes where it slows
      const slow = 1 - Math.abs(Math.cos(TAU * (K0 + k) * u));
      ctx.fillStyle = `rgba(255,251,244,${(0.55 + 0.45 * (0.4 + 0.6 * slow)).toFixed(3)})`;
      ctx.fillText(text[k], lx, ly);
      x += widths[k] + gap;
    }
  },
};
