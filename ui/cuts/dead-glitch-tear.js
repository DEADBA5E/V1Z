// dead-glitch-tear — a frame torn by a rolling horizontal-sync rupture.
//
// Thin vertical threads (a faint signal) fill the frame; a jagged crack rolls
// down it, and across the crack the threads break and slip sideways, so the two
// halves of the picture no longer line up. Every beat the slip snaps wider; a
// drop tears the crack open into a band of static streaks. Light on nothing.

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const N = 40;
const XS = Array.from({ length: N }, (_, k) => hash(k * 11 + 5) * 2 - 1); // -1..1, stable thread x offsets

export default {
  name: "dead-glitch-tear",
  about: "a frame torn by a rolling sync rupture: vertical threads break and slip sideways across a jagged crack, every beat the slip snaps, a drop tears it open",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 3);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the crack rolls down the frame (vertical hold drifting), kicked on the beat
    const yc = h * ((t * (0.10 + 0.12 * c.low)) % 1.0) + (hash(c.beat) - 0.5) * h * 0.25 * strike;
    // the slip across the crack, in pixels
    const slip = (6 + 30 * c.full) * (1 + 6 * strike) + (d && d.age < beat ? 70 * (1 - d.age / beat) : 0);
    const slipDir = hash(c.beat * 3) > 0.5 ? 1 : -1;

    // the threads: above the crack at x, below it at x + slip
    ctx.strokeStyle = "rgba(255,252,246,0.18)";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    for (let k = 0; k < N; k++) {
      const x = w * (0.5 + 0.46 * XS[k]);
      ctx.moveTo(x, 0);
      ctx.lineTo(x, yc);
      ctx.moveTo(x + slip * slipDir, yc);
      ctx.lineTo(x + slip * slipDir, h);
    }
    ctx.stroke();

    // the crack itself: a jagged bright line across the frame
    ctx.strokeStyle = `rgba(255,255,252,${(0.30 + 0.30 * strike).toFixed(3)})`;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    const seg = 24;
    ctx.moveTo(0, yc);
    for (let x = 0; x <= w; x += seg) {
      const tooth = (hash(Math.floor(x / seg) + c.beat) - 0.5) * 8 * (0.5 + strike);
      ctx.lineTo(x, yc + tooth);
    }
    ctx.stroke();

    // a drop tears the crack open: a burst of horizontal streaks along it
    if (d && d.age < beat) {
      const k = 1 - d.age / beat;
      ctx.strokeStyle = `rgba(255,255,250,${(0.5 * k).toFixed(3)})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      for (let s = 0; s < 14; s++) {
        const y = yc + (hash(s * 7 + c.beat) - 0.5) * h * 0.12 * k;
        const x0 = w * hash(s * 13 + c.beat);
        const len = w * (0.08 + 0.4 * hash(s * 17 + c.beat));
        ctx.moveTo(x0, y);
        ctx.lineTo(x0 + len, y);
      }
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
