// dead-blade — a single bright blade sweeping the frame like a lighthouse.
//
// One near-white wedge turns around the centre; its sweep rides the mid and high
// bands, its reach the low band. Every beat the blade strikes: its brightness
// spikes on the beat and decays through it. A drop flips the sweep's direction
// and throws the blade out to the edge. Everything is light over nothing: the
// backdrop stays transparent, so the wedge is the one silhouette over MilkDrop.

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
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function dropParity(r, t) {
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") n++; }
  return n;
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-blade",
  about: "one bright blade sweeping the frame: its sweep rides the highs, its reach the bass, every beat a strike, every drop a flip and a throw to the edge",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.62;
    const d = lastDrop(r, t);
    const flip = dropParity(r, t) % 2 === 0 ? 1 : -1;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the sweep angle: a steady turn that follows the mid/high bands
    const speed = 0.55 + 2.4 * c.mid + 0.8 * c.high;
    const theta = (t * speed * flip) % TAU;

    // the strike: bright at the beat, gone by the next
    const strike = Math.pow(1 - c.phase, 3);

    // the reach: the bass extends the blade; a drop throws it to the edge
    let reach = 0.62 + 0.38 * c.low;
    if (d && d.age < 60 / r.bpm) reach += 0.38 * (1 - d.age / (60 / r.bpm));
    const L = R * Math.min(1.15, reach);

    const bright = 0.45 + 0.55 * strike + 0.25 * c.full;

    // a soft trailing wedge, then the blade itself
    const trail = (a0, a1, alpha) => {
      ctx.beginPath();
      ctx.moveTo(cx, cy);
      ctx.arc(cx, cy, L, theta + a0, theta + a1);
      ctx.closePath();
      const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, L);
      g.addColorStop(0, `rgba(255,250,240,${alpha})`);
      g.addColorStop(1, "rgba(255,240,220,0)");
      ctx.fillStyle = g;
      ctx.fill();
    };

    trail(-0.9, -0.08, 0.10 * bright);
    trail(-0.6, -0.05, 0.16 * bright);
    trail(-0.14, 0.14, bright);

    // the hub
    const hub = 2 + 3 * c.full + 4 * strike;
    const hg = ctx.createRadialGradient(cx, cy, 0, cx, cy, hub * 4);
    hg.addColorStop(0, `rgba(255,255,250,${0.55 + 0.45 * strike})`);
    hg.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = hg;
    ctx.beginPath(); ctx.arc(cx, cy, hub * 4, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
