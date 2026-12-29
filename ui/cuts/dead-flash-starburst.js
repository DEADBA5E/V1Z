// dead-flash-starburst — the star a bright point throws through a six-blade
// iris: Fraunhofer diffraction, where the aperture's straight edges scatter
// light into spikes along their normals. A 6-blade iris gives a 6-point star,
// each spike's light falling away from its axis like a sinc squared. Every
// beat the point flares and the spikes reach out; a drop blows the star open
// to the frame. Light on nothing, so only the star sits over MilkDrop.

const TAU = Math.PI * 2, N = 6;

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
  name: "dead-flash-starburst",
  about: "the six-point diffraction star of a bright point through an iris: each beat the point flares and the spikes reach out, a drop opens the star to the frame",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;

    // the point drifts a little, so the star is alive but steady
    const cx = w * (0.5 + 0.13 * Math.sin(t * 0.11));
    const cy = h * (0.42 + 0.1 * Math.sin(t * 0.07 + 1.3));

    // hit on the kick, decay across the beat but keep a faint presence
    const hit = 0.14 + 0.86 * Math.exp(-c.phase * 1.7);
    let blow = 0;
    if (d && d.age < 1.4 * beatLen) blow = Math.pow(1 - d.age / (1.4 * beatLen), 2);

    const R = Math.min(w, h);
    const base = R * 0.40 * (0.55 + 0.45 * c.full) * (1 + 1.1 * blow);
    const a0 = t * 0.05;
    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // three strokes a spike: a wide soft one, a mid one, a bright core
    for (const [lw, alpha, reach] of [[7, 0.10, 1.0], [2.4, 0.30, 0.88], [0.9, 0.95, 0.72]]) {
      ctx.strokeStyle = `rgba(255,250,240,${alpha * hit})`;
      ctx.lineWidth = lw;
      ctx.lineCap = "round";
      ctx.beginPath();
      for (let k = 0; k < N; k++) {
        const a = a0 + (k * TAU) / N;
        const L = base * reach;
        const dx = Math.cos(a), dy = Math.sin(a);
        const r0 = R * 0.045;
        ctx.moveTo(cx + dx * r0, cy + dy * r0);
        ctx.lineTo(cx + dx * (r0 + L), cy + dy * (r0 + L));
      }
      ctx.stroke();
    }

    // the core: a soft halo and a bright centre
    const core = R * 0.055 * (1 + 0.6 * hit + 0.7 * blow);
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, core);
    g.addColorStop(0, `rgba(255,255,250,${0.95 * hit})`);
    g.addColorStop(0.35, `rgba(255,250,240,${0.5 * hit})`);
    g.addColorStop(1, "rgba(255,248,236,0)");
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(cx, cy, core, 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
