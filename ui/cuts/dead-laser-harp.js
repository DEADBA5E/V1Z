// dead-laser-harp — a row of light sheets, plucked like a harp.
//
// A scanning flat leaves a vertical sheet of light hanging in the haze; a row
// of them is a laser harp, and here the track plays it. The sheets stand in a
// line across the frame and each one answers its own slice of the spectrum —
// the bass sheets at one end, the highs at the other — rising and brightening
// as its band is struck. The kick strums a fast arpeggio across the row and a
// drop hits every sheet at once. Light on nothing: only the sheets and the
// bright pluck-lines are drawn.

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
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full), at: (tt) => { const uu = Math.max(0, Math.min(e.full.length - 1, tt * hz)); const ii = Math.floor(uu), jj = Math.min(e.full.length - 1, ii + 1), ff = uu - ii; return (arr) => arr[ii] + (arr[jj] - arr[ii]) * ff; } };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const STRINGS = 9;

export default {
  name: "dead-laser-harp",
  about: "a row of light sheets plucked like a harp: each answers its own band, the bass at one end and the highs at the other; the kick strums an arpeggio, the drop hits every sheet",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const margin = w * 0.08;
    const span = w - margin * 2;
    const top = h * 0.18, bottom = h * 0.86;

    // the kick strums an arpeggio: a pluck sweeps across the strings
    const arp = c.phase; // 0..1 across the beat
    for (let k = 0; k < STRINGS; k++) {
      const f = STRINGS === 1 ? 0 : k / (STRINGS - 1);
      const x = margin + f * span;
      // each string reads its own slice of the spectrum: low at one end, high
      // at the other, mids in the middle
      const band = c.at(t - f * 0.03);
      const lvl = f < 0.5 ? band(r.energy.low) * (1 - f * 2) + band(r.energy.mid) * (f * 2)
                          : band(r.energy.mid) * (2 - f * 2) + band(r.energy.high) * (f * 2 - 1);
      // the arpeggio plucks each string as the sweep passes it
      const pluck = Math.exp(-Math.pow((f - arp) * STRINGS * 0.8, 2)) * strike;
      // the drop hits every string at once
      let all = 0;
      if (d && d.age < beat) all = Math.pow(1 - d.age / beat, 2);

      const amp = Math.min(1, lvl * 0.8 + pluck + all);
      const height = (bottom - top) * (0.2 + 0.8 * amp);
      const y0 = bottom - height;

      // the sheet: a narrow vertical beam, brightest at its crown. A soft haze
      // column, then a bright thin core, then the pluck-line where it is struck.
      const core = Math.min(1, (0.35 + 0.65 * amp) * (0.45 + 0.55 * c.full));
      const grad = ctx.createLinearGradient(0, bottom, 0, y0);
      grad.addColorStop(0, "rgba(255,244,228,0.04)");
      grad.addColorStop(0.6, `rgba(255,247,236,${core * 0.35})`);
      grad.addColorStop(1, `rgba(255,250,242,${core * 0.7})`);
      ctx.fillStyle = grad;
      ctx.fillRect(x - w * 0.007, y0, w * 0.014, height);
      // the bright core line of the beam
      ctx.strokeStyle = `rgba(255,251,244,${core})`;
      ctx.lineWidth = Math.max(0.8, 1.2 + 1.6 * pluck);
      ctx.beginPath();
      ctx.moveTo(x, y0);
      ctx.lineTo(x, bottom);
      ctx.stroke();

      // the pool of light where the beam meets the floor
      const pool = ctx.createRadialGradient(x, bottom, 0, x, bottom, w * 0.02 * (1 + amp));
      pool.addColorStop(0, `rgba(255,251,244,${core * 0.7})`);
      pool.addColorStop(1, "rgba(255,246,232,0)");
      ctx.fillStyle = pool;
      ctx.beginPath(); ctx.arc(x, bottom, w * 0.02 * (1 + amp), 0, TAU); ctx.fill();

      // the bright pluck-line at the sheet's crown
      ctx.strokeStyle = `rgba(255,252,248,${Math.min(1, (0.5 + 0.5 * amp) * (0.6 + 0.4 * strike))})`;
      ctx.lineWidth = Math.max(1, 1.6 + 2.4 * pluck);
      ctx.beginPath();
      ctx.moveTo(x - w * 0.014, y0);
      ctx.lineTo(x + w * 0.014, y0);
      ctx.stroke();
    }

    // the floor the strings stand on: a faint baseline
    ctx.strokeStyle = `rgba(255,246,232,${0.2 + 0.3 * c.full})`;
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(margin * 0.5, bottom);
    ctx.lineTo(w - margin * 0.5, bottom);
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
