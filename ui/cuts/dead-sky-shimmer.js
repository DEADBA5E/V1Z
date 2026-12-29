// dead-sky-shimmer — heat shimmer: the air above hot ground bends every sight
// line, so the horizon and the layers above it wobble and slowly rise. Each
// line is a layer of air whose refractive index is going up; the mids set how
// hard it bends, the lows how fast it rises, the highs how bright it glints,
// and a drop sends one big shimmer pulse through the whole field.

const N = 9;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const at = (tt) => { const u = Math.max(0, Math.min(e.full.length - 1, tt * hz)); const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i; return (a) => a[i] + (a[j] - a[i]) * f; };
  return { beat: b, phase, bar, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-sky-shimmer",
  about: "heat shimmer: the air above hot ground bends every sight line, so the horizon and the layers above it wobble and rise; the mids bend it, a drop sends one big pulse through",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    let pulse = 0;
    if (d && d.age < beat) pulse = 0.5 * Math.pow(1 - d.age / beat, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const amp = (3 + 14 * c.mid) * (1 + pulse);
    const NX = 80;

    for (let i = 0; i < N; i++) {
      // the lines sit low, above the hot ground, and bob slowly as heat rises
      const yBase = h * (0.3 + 0.055 * i);
      const bob = Math.sin(t * 0.35 + i * 0.9) * h * 0.03 * (0.5 + 0.5 * c.low);
      const yy = yBase + bob;
      const a = (0.3 + 0.5 * (1 - i / N)) * (1 + pulse) * (0.7 + 0.3 * c.high);
      ctx.strokeStyle = `rgba(255,253,249,${Math.min(0.85, a)})`;
      ctx.lineWidth = 1.0 + (i / N) * 0.7;
      ctx.beginPath();
      for (let k = 0; k <= NX; k++) {
        const x = (k / NX) * w;
        // several travelling waves of different length, so the line shimmers not sways
        const y = yy
          + Math.sin(x * 0.011 + t * 2.6 + i * 0.8) * amp * (0.55 + 0.45 * c.full)
          + Math.sin(x * 0.023 - t * 1.7 + i * 1.3) * amp * 0.4
          + Math.sin(x * 0.05 + t * 4.1) * amp * 0.18;
        if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
