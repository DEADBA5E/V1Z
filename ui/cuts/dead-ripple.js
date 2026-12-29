// dead-ripple — rings that break on the surface, one each beat, a burst each drop.
//
// The centre drops a stone every beat: a ring spreads from it, thinning and
// fading as it goes. A drop drops many stones at once — a burst of rings and a
// bright flash where they land. How far and fast a ring travels follows the
// full band; the lows fatten the rings, the highs sharpen them. Light on
// nothing: the backdrop stays transparent, so only the rings sit over MilkDrop.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const beatLen = (r) => 60 / r.bpm;
const ringLifetime = (r) => 3 * beatLen(r);

export default {
  name: "dead-ripple",
  about: "rings breaking on a still surface: one each beat, a burst each drop; the full band carries them, the lows fatten them, the highs sharpen them",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.66;
    const life = ringLifetime(r);
    const d = lastDrop(r, t);
    const travel = 0.55 + 0.45 * c.full;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // one ring per beat, over the last few beats
    const first = Math.max(0, c.beat - 3);
    for (let b = first; b <= c.beat; b++) {
      const age = t - r.beats[b];
      if (age < 0 || age > life) continue;
      const k = age / life;
      const rad = R * (0.06 + 0.94 * k) * travel;
      const alpha = 0.85 * Math.pow(1 - k, 2) * (0.5 + 0.5 * c.low);
      const lw = Math.max(0.6, (1 - k) * (3.2 + 5.0 * c.high));
      ctx.strokeStyle = `rgba(255,252,246,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      ctx.arc(cx, cy, rad, 0, TAU);
      ctx.stroke();
    }

    // a drop: a burst of rings from the centre and a bright flash
    if (d && d.age < life) {
      const k = d.age / life;
      for (let s = 0; s < 6; s++) {
        const sk = Math.max(0, k - s * 0.11);
        if (sk > 1) continue;
        const rad = R * (0.05 + 0.95 * sk);
        const alpha = 0.5 * Math.pow(1 - sk, 2);
        ctx.strokeStyle = `rgba(255,255,252,${alpha})`;
        ctx.lineWidth = Math.max(0.6, (1 - sk) * 4);
        ctx.beginPath(); ctx.arc(cx, cy, rad, 0, TAU); ctx.stroke();
      }
      const flash = Math.max(0, 1 - d.age / (0.5 * beatLen(r)));
      const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, R * 0.5);
      g.addColorStop(0, `rgba(255,255,250,${0.7 * flash})`);
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(cx, cy, R * 0.5, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
