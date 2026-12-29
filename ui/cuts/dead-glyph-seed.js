// dead-glyph-seed — the seed of life: seven circles, one within six.
//
// The first day of the creation geometry: one circle, then the compass walks
// its rim — six circles round the one, each through its heart, and the whole
// is the seed from which the flower grows. Here the seed blooms and folds
// with the music: the six petals swell with the lows, the whole turns slowly
// with the mids, and on the beat the heart flashes. A drop is a new genesis:
// the seed bursts outward, each of the seven becoming the heart of a new
// seven — the seed of life becoming the flower — before it folds home.
// Light on nothing.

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
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// the seven centres: one at the origin, six round it at one radius
function seven(R, rot) {
  const pts = [[0, 0]];
  for (let k = 0; k < 6; k++) pts.push([R * Math.cos(rot + k * TAU / 6), R * Math.sin(rot + k * TAU / 6)]);
  return pts;
}

export default {
  name: "dead-glyph-seed",
  about: "the seed of life: one circle within six, blooming and folding with the music; a drop is a genesis — each of the seven bears a new seven",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const ink = Math.min(1, 0.42 + 0.5 * c.full);
    const strike = Math.pow(1 - c.phase, 3);
    const rot = 0.05 * t + 0.3 * c.mid * Math.sin(t * 0.19);
    const R = Math.min(w, h) * 0.185 * (1 + 0.05 * Math.sin(t * 1.1) * (0.4 + 0.6 * c.low));

    // genesis: for a bar after a drop the seed is doubled — each centre bears
    // its own six — then folds home
    let bloom = 0;
    if (d && d.age < 4 * beat) bloom = Math.sin(Math.PI * Math.min(1, d.age / (4 * beat)));

    // the seven circles of the seed
    const centres = seven(R, rot);
    ctx.beginPath();
    for (const [x, y] of centres) {
      ctx.moveTo(cx + x + R, cy + y);
      ctx.arc(cx + x, cy + y, R, 0, TAU);
    }
    ctx.strokeStyle = `rgba(255,249,240,${(0.30 + 0.20 * strike) * ink})`;
    ctx.lineWidth = Math.max(0.8, R * 0.016 * (1 + 0.5 * strike));
    ctx.stroke();

    // the bloom: a second generation around each of the seven
    if (bloom > 0.01) {
      ctx.beginPath();
      for (const [x, y] of centres) {
        const sub = seven(R, rot + TAU / 12);
        for (const [sx, sy] of sub.slice(1)) {
          ctx.moveTo(cx + x + sx * 0.999 + R * bloom, cy + y + sy * 0.999);
          ctx.arc(cx + x + sx * bloom, cy + y + sy * bloom, R, 0, TAU);
        }
      }
      ctx.strokeStyle = `rgba(255,248,238,${0.22 * bloom * ink})`;
      ctx.lineWidth = Math.max(0.6, R * 0.011);
      ctx.stroke();
    }

    // the petals: the six vesicae round the heart, swelling with the lows.
    // Each is the lens of the heart's circle and one petal circle: the heart's
    // 120° arc facing the petal, and the petal's 120° arc facing the heart.
    ctx.beginPath();
    for (let k = 0; k < 6; k++) {
      const a = rot + k * TAU / 6;
      const [x, y] = [cx + R * Math.cos(a), cy + R * Math.sin(a)];
      ctx.moveTo(cx + R * Math.cos(a - TAU / 12), cy + R * Math.sin(a - TAU / 12));
      ctx.arc(cx, cy, R, a - TAU / 12, a + TAU / 12);
      ctx.arc(x, y, R, a + Math.PI - TAU / 12, a + Math.PI + TAU / 12);
      ctx.closePath();
    }
    ctx.strokeStyle = `rgba(255,251,244,${(0.22 + 0.30 * c.low + 0.25 * strike) * ink})`;
    ctx.lineWidth = Math.max(0.9, R * 0.02 * (1 + 0.7 * strike));
    ctx.stroke();

    // the heart: a bright seed, ringing on the beat
    const hr = Math.max(1.4, R * 0.035) * (1 + 0.7 * strike);
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, hr * 5);
    g.addColorStop(0, `rgba(255,253,248,${0.5 + 0.5 * strike})`);
    g.addColorStop(1, "rgba(255,244,228,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(cx, cy, hr * 5, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
