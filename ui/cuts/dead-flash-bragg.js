// dead-flash-bragg — Bragg diffraction of a crystal: the reciprocal lattice is
// a faint square grid of points, and only where the Ewald circle cuts through
// them does a beam diffract — so a ring of bright spots lights on the lattice.
// The highs shorten the wave and widen the circle; every beat the spots flash,
// and a drop sweeps the circle through the lattice, walking the spots outward.
// Light on nothing, so only the spots and their lattice sit over MilkDrop.

const TAU = Math.PI * 2;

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

export default {
  name: "dead-flash-bragg",
  about: "Bragg diffraction: the reciprocal lattice with only the spots on the Ewald circle lit; the highs widen the circle, each beat flashes the spots, a drop sweeps them outward",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;
    const cx = w * 0.5, cy = h * 0.5;
    const s = w * 0.085;
    const rot = t * 0.04;

    let R = w * (0.12 + 0.16 * c.high);
    let boost = 1;
    if (d && d.age < beatLen) { R *= 0.55 + 0.9 * (d.age / beatLen); boost = 1.6; }

    const hit = 0.14 + 0.86 * Math.exp(-c.phase * 1.7);
    const tol = s * 0.55;
    const cr = Math.cos(rot), sr = Math.sin(rot);
    const N = 5;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the reciprocal lattice, faint, batched into one fill
    ctx.fillStyle = "rgba(255,250,240,0.07)";
    ctx.beginPath();
    for (let i = -N; i <= N; i++) for (let j = -N; j <= N; j++) {
      const x = cx + (i * cr - j * sr) * s;
      const y = cy + (i * sr + j * cr) * s;
      ctx.moveTo(x + 0.8, y);
      ctx.arc(x, y, 0.8, 0, TAU);
    }
    ctx.fill();

    // the Ewald circle, faint
    ctx.strokeStyle = "rgba(255,252,246,0.12)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.arc(cx, cy, R, 0, TAU);
    ctx.stroke();

    // the diffraction spots: lattice points the circle passes through
    for (let i = -N; i <= N; i++) for (let j = -N; j <= N; j++) {
      const x = cx + (i * cr - j * sr) * s;
      const y = cy + (i * sr + j * cr) * s;
      const rr = Math.hypot(i, j) * s;
      const wgt = Math.exp(-(((rr - R) / tol) ** 2));
      if (wgt < 0.02) continue;
      const alpha = hit * boost * wgt;
      ctx.fillStyle = `rgba(255,253,246,${0.22 * alpha})`;
      ctx.beginPath(); ctx.arc(x, y, 5.5, 0, TAU); ctx.fill();
      ctx.fillStyle = `rgba(255,255,250,${0.95 * alpha})`;
      ctx.beginPath(); ctx.arc(x, y, 2.2, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
