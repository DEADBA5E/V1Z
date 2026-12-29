// dead-flash-newton — Newton's rings: a lens resting on a flat plate, the
// thin air wedge between them turning one colour into a bullseye of
// interference. The bright rings sit at radii that grow as the square root of
// the order, so the rings crowd tighter and tighter outward. Each beat the
// rings light from the centre out in a wave and fade; the lows push the rings
// wider (a longer wave), the highs pull them thinner and brighter. A drop
// lights the whole bullseye at once. Light on nothing, so the scene shows
// through between the rings.

const TAU = Math.PI * 2, M = 14;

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
  name: "dead-flash-newton",
  about: "Newton's rings: interference through the air wedge of a lens on glass, rings crowding tighter outward; each beat lights them centre-out, a drop lights the whole bullseye",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;
    const cx = w * 0.5, cy = h * 0.5;
    const R = Math.min(w, h) * 0.72;

    // a longer wave (the lows) pushes the rings outward
    const spacing = 0.92 + 0.5 * c.low;
    let dropBurst = 0;
    if (d && d.age < beatLen) dropBurst = Math.exp(-d.age / (0.4 * beatLen));

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    for (let m = 0; m < M; m++) {
      // bright orders at half-integer thickness: radius ~ sqrt(m + 1/2)
      const rad = R * spacing * Math.sqrt((m + 0.5) / M);
      // a wave of light runs from the centre outward across the beat
      const del = c.phase - (m / M) * 0.5;
      let on = 0.12;
      if (del >= 0) on = Math.max(0.12, Math.exp(-del * 2.2));
      if (dropBurst > 0) on = Math.max(on, dropBurst * (1 - m / M));
      const inner = 1 - m / M;
      const alpha = on * (0.25 + 0.75 * inner);
      const lw = Math.max(0.5, inner * (1.6 + 2.2 * c.high));
      ctx.strokeStyle = `rgba(255,251,242,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      ctx.arc(cx, cy, rad, 0, TAU);
      ctx.stroke();
    }

    // the centre: a small bright contact spot
    const core = Math.min(w, h) * 0.05 * (1 + 0.5 * c.full + dropBurst);
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, core);
    g.addColorStop(0, `rgba(255,255,250,${0.35 + 0.6 * Math.exp(-c.phase * 1.7)})`);
    g.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(cx, cy, core, 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
