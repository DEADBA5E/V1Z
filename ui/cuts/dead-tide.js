// dead-tide — a skyline that is the track: three banks of light bars rise and
// fall with the bass, the mids and the highs.
//
// Along the floor, one filled silhouette: the left bank reads the low band, the
// middle the mids, the right the highs, each bar its own slice of that band, so
// the silhouette undulates as the music does. Every beat the bars' crowns flash
// and a window or two lights along the skyline; a drop surges the whole
// skyline up and lets it settle. Light on nothing: above the bars the backdrop
// stays transparent, so the silhouette is the one shape over MilkDrop.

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
  const e = r.energy, hz = e.hz;
  const at = (t) => {
    const u = Math.max(0, Math.min(e.full.length - 1, t * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  return { beat: b, phase, bar, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const hash = (n) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

export default {
  name: "dead-tide",
  about: "a skyline that is the track: the left bank reads the bass, the middle the mids, the right the highs; every beat a flash, every drop a surge",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);

    // a drop surges the whole skyline up, then it settles over two bars
    let surge = 0;
    if (d && d.age < 2 * beat) surge = 0.28 * Math.pow(1 - d.age / (2 * beat), 2);

    const N = 96;
    const base = h * (0.55 + surge);
    const scale = h * 0.5;
    const grad = ctx.createLinearGradient(0, h, 0, h - scale - h * 0.1);
    grad.addColorStop(0, "rgba(255,246,232,0.95)");
    grad.addColorStop(1, "rgba(255,210,170,0.25)");
    ctx.fillStyle = grad;

    for (let k = 0; k < N; k++) {
      const x0 = (k / N) * w, x1 = ((k + 1) / N) * w;
      // each bar reads its band a little behind the one before, so the skyline rolls
      const band = k < N / 3 ? c.at(t - k * 0.02)(r.energy.low) : k < (2 * N) / 3 ? c.at(t - k * 0.02)(r.energy.mid) : c.at(t - k * 0.02)(r.energy.high);
      const lvl = Math.max(0, Math.min(1, band));
      const yh = base + lvl * scale * (0.6 + 0.4 * hash(k * 7 + Math.floor(c.bar)) * (0.4 + 0.6 * c.full));
      const y0 = Math.min(h - 1, yh);
      ctx.fillRect(x0, y0, x1 - x0 - 0.5, h - y0);
    }

    // the crowns flash on the beat; a few windows light along the skyline
    ctx.globalCompositeOperation = "lighter";
    for (let k = 0; k < N; k++) {
      if (hash(k + c.beat * 13) < 0.28) {
        const x0 = (k / N) * w + (w / N) * 0.3;
        const lvl = k < N / 3 ? c.low : k < (2 * N) / 3 ? c.mid : c.high;
        const y0 = Math.min(h - 1, base + lvl * scale * 0.5) + h * 0.1;
        ctx.fillStyle = `rgba(255,252,248,${0.5 + 0.5 * strike})`;
        ctx.fillRect(x0, y0, w / N * 0.35, h * 0.03);
      }
    }
    // a bright thread along the crest on the beat
    ctx.fillStyle = `rgba(255,255,250,${0.25 + 0.6 * strike})`;
    ctx.fillRect(0, Math.max(0, h - h * 0.55 - surge * h) - 1, w, 1.5);
    ctx.globalCompositeOperation = "source-over";
  },
};
