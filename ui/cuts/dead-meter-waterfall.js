// dead-meter-waterfall — the spectrum as a lit surface falling away.
//
// The track's recent past the way a spectrum analyzer's waterfall shows it:
// time runs from the far ridge (three seconds ago) to the front edge (now);
// each row is the spectrum at that moment — the three bands spread across 24
// bins — drawn as one lit ridge line, the rows in perspective so the surface
// falls away to a horizon. The surface only shows where the music is loud: a
// quiet passage is a flat dark plain with the scene under it. A drop raises a
// white front that is seen travelling back into the past.

// --- the reading's beat clock, inlined, with a delay tap ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const at = (tt) => {
    const u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  return { beat: b, bar, phase, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

const BINS = 28;          // slivers across the spectrum
const ROWS = 22;          // rows of time, far to near
const SPAN = 3.0;         // seconds of past shown

export default {
  name: "dead-meter-waterfall",
  about: "the spectrum as a waterfall surface: the track's last three seconds as lit ridge lines receding in perspective, the bands spread across the bins, a drop a white front travelling back",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the plain: from a far horizon to the near bottom edge
    const horizon = h * 0.34, near = h * 1.02;
    const rowK = (k) => k / (ROWS - 1);
    const rowY = (k) => horizon + (near - horizon) * Math.pow(rowK(k), 1.7);
    const rowW = (k) => w * (0.34 + 0.72 * Math.pow(rowK(k), 1.25));
    // the ridge's lift grows toward the viewer
    const lift = (k) => h * 0.30 * (0.12 + 0.88 * Math.pow(rowK(k), 1.4));

    // the spectrum at a moment: three gaussians, low left, mid centre, high right
    const spectrum = (tt, out) => {
      const rd = c.at(tt);
      const low = rd(r.energy.low), mid = rd(r.energy.mid), high = rd(r.energy.high);
      for (let b = 0; b < BINS; b++) {
        const u = b / (BINS - 1);
        const g = (c0, s, v) => v * Math.exp(-Math.pow((u - c0) / s, 2));
        out[b] = Math.min(1, g(0.13, 0.26, low) + g(0.50, 0.20, mid) + g(0.87, 0.16, high));
      }
      return (low + mid + high) / 3;
    };

    // the drop's front, in rows back from now
    let dropRow = -1;
    for (const m of r.moments) {
      if (m.t > t) break;
      if (m.kind === "drop") dropRow = ((t - m.t) / SPAN) * ROWS;
    }

    const ridge = new Array(BINS);
    for (let k = 0; k < ROWS; k++) {
      const tt = t - SPAN * (1 - rowK(k));
      const lvl = spectrum(tt, ridge);
      const y = rowY(k), rw = rowW(k), x0 = (w - rw) / 2, lf = lift(k);
      const front = dropRow >= 0 && dropRow < ROWS ? Math.exp(-Math.pow((k - (ROWS - 1 - dropRow)) / 1.5, 2)) : 0;
      const fade = Math.pow(rowK(k), 1.15);
      ctx.beginPath();
      for (let b = 0; b < BINS; b++) {
        const x = x0 + (b / (BINS - 1)) * rw;
        const yy = y - ridge[b] * lf;
        b === 0 ? ctx.moveTo(x, yy) : ctx.lineTo(x, yy);
      }
      const alpha = Math.min(1, fade * (0.05 + 0.55 * lvl) + 0.85 * front * fade);
      if (alpha > 0.02) {
        ctx.strokeStyle = `rgba(255,249,238,${alpha})`;
        ctx.lineWidth = Math.max(0.7, (0.5 + 2.1 * rowK(k)) * (h / 540));
        ctx.stroke();
      }
    }

    // now's lip, struck on the beat
    const strike = Math.pow(1 - c.phase, 2);
    const lvl = spectrum(t, ridge);
    const y = rowY(ROWS - 1), rw = rowW(ROWS - 1), x0 = (w - rw) / 2, lf = lift(ROWS - 1);
    ctx.strokeStyle = `rgba(255,255,250,${0.30 + 0.40 * strike + 0.25 * lvl})`;
    ctx.lineWidth = Math.max(1.4, 2.6 * (h / 540));
    ctx.beginPath();
    for (let b = 0; b < BINS; b++) {
      const x = x0 + (b / (BINS - 1)) * rw;
      b === 0 ? ctx.moveTo(x, y - ridge[b] * lf) : ctx.lineTo(x, y - ridge[b] * lf);
    }
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
