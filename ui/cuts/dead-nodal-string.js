// dead-nodal-string — the harmonic series of a plucked string, one string a
// partial.
//
// A string fixed at both ends vibrates in standing waves y_k(x,t) =
// A_k·sin(kπx/L)·cos(2π f_k t), the k-th partial with k−1 nodes where the
// string never moves. Here the first eight partials hang as their own strings,
// the fundamental at the bottom and the octave-and-fifths above it, each rung
// loud when its slice of the spectrum is: the bass drives the low partials,
// the mids the middle, the highs the top. Each partial oscillates at its true
// frequency f_k = k·f₁ (f₁ one cycle every two beats), and a drop plucks the
// whole set at once. Light on nothing: only the strings and their pinned nodes
// are drawn.

const TAU = Math.PI * 2;
const N = 8;

// --- the reading's beat clock, inlined ---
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
  const at = (tt) => {
    const uu = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const ii = Math.floor(uu), jj = Math.min(e.full.length - 1, ii + 1), ff = uu - ii;
    return (arr) => arr[ii] + (arr[jj] - arr[ii]) * ff;
  };
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-nodal-string",
  about: "the harmonic series as a harp of standing waves: eight partials, each its own string at its true frequency, rung by its band; a drop plucks the whole set",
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

    const L = w * 0.8, ox = (w - L) / 2;
    const top = h * 0.13, bot = h * 0.87;
    const gap = (bot - top) / (N - 1);

    // f1: one cycle every two beats; partial k at k·f1, its true ratio
    const f1 = (r.bpm / 60) / 2;

    let pluck = 0;
    if (d && d.age < beat) pluck = Math.pow(1 - d.age / beat, 1.5);

    const A0 = gap * 0.34;
    const S = 72;

    for (let k = 1; k <= N; k++) {
      const f = (k - 1) / (N - 1);
      // each partial reads its own slice of the spectrum
      const band = c.at(t - f * 0.05);
      const lvl = f < 0.4 ? band(r.energy.low) * (1 - f / 0.4) + band(r.energy.mid) * (f / 0.4)
        : band(r.energy.mid) * (1 - (f - 0.4) / 0.6) + band(r.energy.high) * ((f - 0.4) / 0.6);
      const amp = Math.min(1, lvl + 0.9 * pluck * (1 - f * 0.5));
      if (amp < 0.02) continue;
      const y = top + f * (bot - top);
      const A = A0 * amp;
      const osc = Math.cos(TAU * f1 * k * t + k * 1.7);

      // a faint wide glow, then a bright core
      const draw = (lw, a) => {
        ctx.beginPath();
        for (let i = 0; i <= S; i++) {
          const s = i / S;
          const x = ox + s * L;
          const yy = y - A * Math.sin(k * Math.PI * s) * osc;
          if (i === 0) ctx.moveTo(x, yy); else ctx.lineTo(x, yy);
        }
        ctx.strokeStyle = `rgba(255,250,242,${a})`;
        ctx.lineWidth = lw;
        ctx.lineCap = "round";
        ctx.stroke();
      };
      const env = 0.4 + 0.6 * c.full;
      draw(4.2, 0.10 * amp * env);
      draw(1.5, (0.35 + 0.6 * amp) * env);
    }

    // the nodes: where each partial never moves, a pinned bright point
    ctx.fillStyle = `rgba(255,255,250,${0.35 + 0.3 * c.full})`;
    ctx.beginPath();
    for (let k = 1; k <= N; k++) {
      const y = top + ((k - 1) / (N - 1)) * (bot - top);
      for (let j = 0; j <= k; j++) {
        const x = ox + (j / k) * L;
        ctx.moveTo(x + 1.6, y); ctx.arc(x, y, 1.6, 0, TAU);
      }
    }
    ctx.fill();

    // the two bridges the strings hang between
    ctx.strokeStyle = `rgba(255,246,232,${0.25 + 0.2 * c.full + 0.3 * strike})`;
    ctx.lineWidth = 1.6;
    ctx.beginPath();
    ctx.moveTo(ox, top - 4); ctx.lineTo(ox, bot + 4);
    ctx.moveTo(ox + L, top - 4); ctx.lineTo(ox + L, bot + 4);
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
